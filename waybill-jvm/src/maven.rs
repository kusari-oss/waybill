//! Read Maven/Java package metadata from `pom.xml` files and JAR archives.
//!
//! Two source kinds (R4):
//!
//! - **pom.xml** → `sbom_tier = "source"`. Build-authoritative: these
//!   are the coordinates the build WILL resolve when Maven runs.
//!   `<dependencies>` edges feed the relationship graph. Unresolved
//!   `${property}` placeholders demote the entry to `sbom_tier =
//!   "design"` and populate `requirement_range`.
//! - **JAR/WAR/EAR archives** → `sbom_tier = "analyzed"`. We crack the
//!   archive open, read every `META-INF/maven/<group>/<artifact>/pom.properties`
//!   entry (shaded / fat-jar vendored coordinates), and emit one
//!   component per entry. `MANIFEST.MF` fills in the main artifact
//!   when pom.properties is absent.
//!
//! Transitive dep-graph enrichment: Maven's local repo at
//! `~/.m2/repository/<group-as-path>/<artifact>/<version>/<artifact>-<version>.pom`
//! has each transitive dep's own pom.xml. When the repo is present,
//! the reader fetches each dep's upstream pom and extracts its
//! `<dependencies>` block to populate outbound edges — same shape as
//! the Go module-cache walker. Cache-absent scans still emit the
//! root → direct-dep edges; transitive nodes stay flat.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use waybill_common::types::license::SpdxExpression;
use waybill_common::types::purl::{encode_purl_segment, Purl};

use waybill_catalog::entry::PackageDbEntry;
use waybill_catalog::entry::{add_management_records, ManagementRecord};
use waybill_catalog::declared_license::{self, LicenseJoin};

// Milestone 664 US2 T039: shared-walker migration types.
use waybill_catalog::walk_registry::{
    globset_from_patterns, globset_from_patterns_case_insensitive, ReaderId,
    ReaderRegistration, ReaderRegistryBuilder, SharedWalker, SharedWalkerContext,
};
use std::sync::{Arc, Mutex};

/// Per-scan state — 2 vectors matching the legacy 2 walker sites'
/// distinct outputs. Post-T039 both walkers see the SAME set of poms
/// (since the shared walker's default skip includes `target/` and the
/// two legacy walkers were only differentiated by target-visiting
/// behavior). Kept as two vectors for API consistency with legacy call
/// sites in `finalize()`.
#[derive(Default, Debug)]
pub struct MavenDiscoveredPaths {
    pub pom_files: Vec<PathBuf>,
    pub jar_files: Vec<PathBuf>,
}

/// Per-file callback. Dispatches by basename / extension
/// case-insensitively per legacy `to_ascii_lowercase` checks.
fn on_maven_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    let Some(state) = ctx.state::<Mutex<MavenDiscoveredPaths>>(ReaderId::MAVEN) else {
        return;
    };
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else { return };
    let name_lower = name.to_ascii_lowercase();
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    if name_lower == "pom.xml" {
        guard.pom_files.push(path.to_path_buf());
    } else if name_lower.ends_with(".jar")
        || name_lower.ends_with(".war")
        || name_lower.ends_with(".ear")
    {
        guard.jar_files.push(path.to_path_buf());
    }
}

/// Spec 1696: the coordinate the scan target's own jar was recognised
/// by, when there is one (`read_all` copies it to its result).
pub static SCAN_TARGET_COORD: waybill_catalog::facts::FactDecl<ScanTargetCoord> =
    waybill_catalog::facts::FactDecl {
        id: "maven-scan-target-coord",
        rule: waybill_catalog::facts::Rule::KeepFirst,
        to_json: None,
    };

/// Spec 1723: the scan target's own coordinate, as a document fact. It has
/// no row of its own; root selection, the orphan classifier and OpenVEX
/// read it, and `pass:scan-target-coord` removes it when a Maven main
/// module covers it. It names the scan's subject, so an archive member's is
/// dropped and counted.
pub static SCAN_TARGET_COORD_DOC: waybill_catalog::facts::DocumentFact<ScanTargetCoord> =
    waybill_catalog::facts::DocumentFact {
        id: "maven-scan-target-coord",
        keys: &[],
        rows: |_| Vec::new(),
        across: waybill_catalog::facts::Across::ParentOnly,
        rebase: None,
    };

/// Spec 1985 (FR-010, R7): the module directories the scan root's `pom.xml`
/// reaches through `<modules>`, for `--project-discovery=root-only`.
pub static ROOT_MODULE_DIRS: waybill_catalog::facts::FactDecl<Vec<String>> =
    waybill_catalog::facts::FactDecl {
        id: "maven-root-module-dirs",
        rule: waybill_catalog::facts::Rule::KeepFirst,
        to_json: None,
    };

/// Spec 1985 (FR-010): the same, as a document fact. It has no row of its
/// own; `pass:project-discovery` reads it, beside Haskell's declared packages.
pub static ROOT_MODULE_DIRS_DOC: waybill_catalog::facts::DocumentFact<Vec<String>> =
    waybill_catalog::facts::DocumentFact {
        id: "maven-root-module-dirs",
        keys: &[],
        rows: |_| Vec::new(),
        across: waybill_catalog::facts::Across::ParentOnly,
        rebase: None,
    };

/// Spec 1985 (FR-010, R7): the module directories the scan root's `pom.xml`
/// reaches through `<modules>`, modules of modules included: relative to the
/// root, `/`-separated, each holding the POM its parent names. A module
/// outside the root is not followed: a scan reads nothing outside its root.
pub fn root_module_dirs(root: &Path) -> Vec<String> {
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut out: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut queue: Vec<PathBuf> = vec![root.join("pom.xml")];
    while let Some(pom) = queue.pop() {
        let Ok(bytes) = std::fs::read(&pom) else {
            continue;
        };
        let Some(dir) = pom.parent().map(Path::to_path_buf) else {
            continue;
        };
        for module in parse_pom_xml(&bytes).modules {
            let target = dir.join(&module);
            let module_pom = if target.is_file() { target } else { target.join("pom.xml") };
            let Ok(module_pom) = std::fs::canonicalize(&module_pom) else {
                continue;
            };
            if !module_pom.starts_with(&root) || !seen.insert(module_pom.clone()) {
                continue;
            }
            if let Some(rel) = module_pom.parent().and_then(|d| d.strip_prefix(&root).ok()) {
                let rel = rel.to_string_lossy().replace('\\', "/");
                if !rel.is_empty() {
                    out.insert(rel);
                }
            }
            queue.push(module_pom);
        }
    }
    out.into_iter().collect()
}

/// Spec 1985 (FR-011, R8): every JAR an entry cites (its own file, or the
/// outer archive of a nested one), by path and inode.
fn jar_claims(entries: &[PackageDbEntry]) -> waybill_catalog::catalog::PathClaims {
    let mut claims = waybill_catalog::catalog::PathClaims::default();
    for entry in entries {
        for cited in std::iter::once(&entry.source_path).chain(entry.extra_source_paths.iter()) {
            let outer = cited.split('!').next().unwrap_or(cited);
            let lower = outer.to_ascii_lowercase();
            if !(lower.ends_with(".jar") || lower.ends_with(".war") || lower.ends_with(".ear")) {
                continue;
            }
            let path = PathBuf::from(outer);
            if !path.is_file() {
                continue;
            }
            #[cfg(unix)]
            if let Ok(meta) = std::fs::metadata(&path) {
                use std::os::unix::fs::MetadataExt;
                claims.inodes.insert((meta.dev(), meta.ino()));
            }
            claims.paths.insert(path);
        }
    }
    claims
}

/// Spec 1696: this reader as a cataloger. The one way a scan runs it.
///
/// It reads the claimed paths of the catalogers before it: a jar on a
/// claimed path is still reported, tagged as co-owned, and is not taken
/// for the scan's own build output.
pub struct MavenCataloger;

impl waybill_catalog::catalog::Cataloger for MavenCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("maven"), Tier("analyzed"), Tier("design"), Tier("source"), Evidence("archive"), Evidence("manifest")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        ReaderId::MAVEN
    }

    fn covers(&self) -> &'static [&'static str] {
        &["maven"]
    }

    fn reads_claims(&self) -> bool {
        true
    }

    /// Spec 1985 (FR-011, R8): the JARs it identified, so the binary tier does
    /// not list each one again as a file. Measured first: the tier emits
    /// nothing from a JAR's contents (`measurements/jar-contents.md`).
    fn claims(&self) -> waybill_catalog::catalog::ClaimKind {
        waybill_catalog::catalog::ClaimKind::Other
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        // Spec 1960 (clarification 5): a file an import claims is not
        // reported, so no `co-owned-by` is guessed for it.
        let mut paths = extract_paths(registration);
        paths.pom_files.retain(|p| !ctx.imported_claims.holds(p));
        paths.jar_files.retain(|p| !ctx.imported_claims.holds(p));
        let (entries, scan_target_coord, unread) = finalize_with_unread(
            paths,
            ctx.root,
            ctx.include_dev,
            ctx.include_declared_deps,
            &ctx.claims.paths,
            #[cfg(unix)]
            &ctx.claims.inodes,
            ctx.scan_target_name,
            ctx.scan_mode,
            ctx.exclude_set,
        );
        let claims = jar_claims(&entries);
        let mut output = waybill_catalog::catalog::CatalogOutput::from_entries(entries).with_claims(claims);
        if !unread.is_empty() {
            output = output.with_fact(&waybill_catalog::identity_records::UNNAMED_DECLARATIONS, unread);
        }
        let module_dirs = root_module_dirs(ctx.root);
        if !module_dirs.is_empty() {
            output = output.with_fact(&ROOT_MODULE_DIRS, module_dirs);
        }
        Ok(match scan_target_coord {
            Some(coord) => output.with_fact(&SCAN_TARGET_COORD, coord),
            None => output,
        })
    }
}

/// Build the `ReaderRegistration`.
///
/// T039 (2026-08-23): declares `descend_into: ["target"]` per
/// contract C10 so the shared walker enters `target/` subtrees.
/// Legacy behavior: `find_maven_artifacts` visited target/ (for
/// jars + poms); `find_top_level_poms` skipped target/ (for main-
/// module emission). The C10 scoping guarantee keeps target/-
/// visibility maven-only — non-maven readers still see target/ as
/// skipped, preserving byte-identity for the 21 other migrated readers.
/// The main-module target/-skip is enforced inside `finalize()` via
/// ancestor-path filter (see `pom_paths_for_main_modules` below).
fn registration() -> anyhow::Result<ReaderRegistration> {
    let patterns = globset_from_patterns_case_insensitive(&[
        "**/pom.xml",
        "**/*.jar",
        "**/*.war",
        "**/*.ear",
    ])?;
    let descend_into = globset_from_patterns(&["target"])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::MAVEN,
        state: Some(Arc::new(Mutex::new(MavenDiscoveredPaths::default()))),
        patterns,
        on_file: Some(on_maven_file),
        on_dir: None,
        descend_into: Some(descend_into.into()),
    })
}

fn extract_paths(registration: &ReaderRegistration) -> MavenDiscoveredPaths {
    let Some(state_arc) = registration.state.as_ref() else {
        return MavenDiscoveredPaths::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<MavenDiscoveredPaths>>() else {
        return MavenDiscoveredPaths::default();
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
    include_dev: bool,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> Vec<PackageDbEntry> {
    let reg = match registration() {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!(target: "waybill::scan_fs::package_db::maven", error = %err, "maven: registration() failed");
            return Vec::new();
        }
    };
    let registry = match ReaderRegistryBuilder::new().register(reg).build() {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!(target: "waybill::scan_fs::package_db::maven", error = %err, "maven: build() failed");
            return Vec::new();
        }
    };
    let mut walker = SharedWalker::new(rootfs, &registry, exclude_set)
        .with_max_depth(MAX_PROJECT_ROOT_DEPTH);
    walker.run();
    let _ = walker.finish();
    let maven_reg = registry
        .registrations()
        .iter()
        .find(|r| r.reader_id == ReaderId::MAVEN)
        .expect("maven registration must be present");
    let paths = extract_paths(maven_reg);
    let claimed = std::collections::HashSet::new();
    #[cfg(unix)]
    let claimed_inodes = std::collections::HashSet::new();
    let (entries, _scan_target) = finalize(
        paths,
        rootfs,
        include_dev,
        true,
        &claimed,
        #[cfg(unix)]
        &claimed_inodes,
        None,
        waybill_catalog::options::ScanMode::Path,
        exclude_set,
    );
    entries
}

/// Milestone 052/part-2: map a Maven `<scope>` string to
/// `LifecycleScope`. `test` → Test; `provided` → Build (compile-only,
/// not bundled at runtime); `compile` / `runtime` / `system` / `import`
/// / absent → Runtime. Unknown scope values fall through to None.
fn lifecycle_scope_from_maven(
    scope: Option<&str>,
) -> Option<waybill_common::resolution::LifecycleScope> {
    use waybill_common::resolution::LifecycleScope;
    match scope {
        Some("test") => Some(LifecycleScope::Test),
        Some("provided") => Some(LifecycleScope::Build),
        Some("compile") | Some("runtime") | Some("system") | Some("import") | None => {
            Some(LifecycleScope::Runtime)
        }
        Some(_) => None,
    }
}

// Maven multi-module projects nest pom.xml + src/main/{java,resources}/
// + nested-modules; 6 covers any realistic layout including spark-style
// module hierarchies. Defense-in-depth backstop for the canonicalize-
// keyed visited-set primary mechanism. Per milestone-054 FR-003.
const MAX_PROJECT_ROOT_DEPTH: usize = 6;
/// Per-entry size cap inside JARs; 64 MB is well beyond real pom.properties.
const MAX_JAR_ENTRY_BYTES: u64 = 64 * 1024 * 1024;

// ---------------------------------------------------------------------------
// Maven repo cache lookup — for transitive dep-graph reconstruction
// ---------------------------------------------------------------------------

/// Candidate local-repo roots for a given scan. Populated once per
/// scan. Layout: `<root>/<group-as-path>/<artifact>/<version>/<artifact>-<version>.pom`.
///
/// Roots are split by scope: `rootfs_roots` sit under the scanned
/// rootfs and are safe to walk unconditionally (they belong to the
/// scan target); `host_roots` come from the invoker's environment
/// (`$HOME`, `$M2_REPO`, `$MAVEN_HOME`) and are used for per-coord
/// BFS lookups but never enumerated wholesale — otherwise a developer
/// running waybill against a project fixture would drag every cached
/// artifact on their laptop into the SBOM.
/// Maven coord identified as the scan subject: in a directory scan, a JAR
/// whose artifactId matches the target name (Fix B), or the root's own
/// `target/<artifactId>-<version>.jar` (spec 1972). Root selection can
/// make it the document's subject.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScanTargetCoord {
    pub group: String,
    pub artifact: String,
    pub version: String,
}

impl ScanTargetCoord {
    /// Spec 1972 (#1980): the subject's one reference in every format,
    /// `pkg:maven/<group>/<artifact>@<version>`, each segment encoded.
    pub fn purl(&self) -> String {
        format!(
            "pkg:maven/{}/{}@{}",
            encode_purl_segment(&self.group),
            encode_purl_segment(&self.artifact),
            encode_purl_segment(&self.version),
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct MavenRepoCache {
    rootfs_roots: Vec<PathBuf>,
    host_roots: Vec<PathBuf>,
    /// Spec 1985 (FR-006): `--maven-host-repository` was given, so the host's
    /// local repository is read (whether or not it exists). C151 says so.
    pub host_requested: bool,
    /// Spec 1985 (FR-008): the online fallback for a parent or BOM absent from
    /// the tree (and the opted-in host repository); one per scan.
    online: Option<std::sync::Arc<crate::maven_requirements::ParentLookup>>,
}

/// Spec 1985 (FR-006): the env var `--maven-host-repository` sets.
pub const HOST_REPOSITORY_ENV: &str = "WAYBILL_MAVEN_HOST_REPOSITORY";

/// Provenance of fetched POM bytes.
///
/// `Rootfs` — the `.pom` came from the scanned rootfs's
/// `.m2/repository/` (or was embedded in a scanned JAR via
/// `PomStore`). Represents actual bytes present on the scanned
/// filesystem — in scope under the artifact-SBOM principle.
///
/// `Host` — the `.pom` was satisfied from the operator's host
/// caches (`$HOME/.m2`, `$M2_REPO`, `$MAVEN_HOME`). Used for
/// parent-chain and BOM-import resolution so property interpolation
/// and inherited `<dependencyManagement>` stay correct, but does
/// NOT represent an artifact in the scanned image. Emission sites
/// gate on `Rootfs` to avoid leaking host cache contents into the
/// scanned-image SBOM.
///
/// See docs/reference/sbom-scopes.md for
/// the broader on-disk-vs-declared framing this supports.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PomSource {
    Rootfs,
    Host,
}

impl MavenRepoCache {
    /// Discover candidate `~/.m2/repository` style directories.
    /// Priority order (earlier entries win when multiple roots carry
    /// the same pom):
    /// 1. `$M2_REPO` / `$MAVEN_HOME/repository` when set.  *(host)*
    /// 2. `$HOME/.m2/repository` (most dev machines).        *(host)*
    /// 3. `<rootfs>/root/.m2/repository` (conventional container
    ///    images that pre-populate the cache as root).      *(rootfs)*
    /// 4. `<rootfs>/home/*/.m2/repository`.                 *(rootfs)*
    /// 5. `<rootfs>/usr/share/maven-repo` (Debian's system-Maven
    ///    repo).                                             *(rootfs)*
    ///
    /// Only rootfs-scoped roots are visited by
    /// [`walk_rootfs_poms`](Self::walk_rootfs_poms). Host roots are
    /// still consulted by [`read_pom`](Self::read_pom) and
    /// [`read_artifact_hash`](Self::read_artifact_hash) — the BFS
    /// benefits from them when resolving transitive deps.
    pub fn discover(rootfs: &Path) -> Self {
        let mut rootfs_roots: Vec<PathBuf> = Vec::new();
        let mut host_roots: Vec<PathBuf> = Vec::new();
        let mut seen: HashSet<PathBuf> = HashSet::new();

        let try_add = |candidate: PathBuf,
                       bucket: &mut Vec<PathBuf>,
                       seen: &mut HashSet<PathBuf>| {
            let canonical = std::fs::canonicalize(&candidate).unwrap_or(candidate.clone());
            if !seen.insert(canonical) {
                return;
            }
            if candidate.is_dir() {
                bucket.push(candidate);
            }
        };

        // Spec 1985 (FR-006, #2100): the host's repository is read only when
        // asked for. A scan otherwise reads nothing outside its tree, so one
        // commit gives one document on every host.
        let host_requested = std::env::var(HOST_REPOSITORY_ENV).is_ok_and(|v| !v.is_empty());
        if host_requested {
            if let Ok(env) = std::env::var("M2_REPO") {
                if !env.is_empty() {
                    try_add(PathBuf::from(&env), &mut host_roots, &mut seen);
                }
            }
            if let Ok(env) = std::env::var("MAVEN_HOME") {
                if !env.is_empty() {
                    try_add(
                        PathBuf::from(&env).join("repository"),
                        &mut host_roots,
                        &mut seen,
                    );
                }
            }
            if let Ok(home) = std::env::var("HOME") {
                if !home.is_empty() {
                    try_add(
                        PathBuf::from(&home).join(".m2/repository"),
                        &mut host_roots,
                        &mut seen,
                    );
                }
            }
        }
        try_add(
            rootfs.join("root/.m2/repository"),
            &mut rootfs_roots,
            &mut seen,
        );
        if let Ok(home_dir) = std::fs::read_dir(rootfs.join("home")) {
            for entry in home_dir.flatten() {
                let candidate = entry.path().join(".m2/repository");
                try_add(candidate, &mut rootfs_roots, &mut seen);
            }
        }
        try_add(
            rootfs.join("usr/share/maven-repo"),
            &mut rootfs_roots,
            &mut seen,
        );

        MavenRepoCache {
            rootfs_roots,
            host_roots,
            host_requested,
            online: Some(std::sync::Arc::new(
                crate::maven_requirements::ParentLookup::from_env(),
            )),
        }
    }

    /// Test-only helper: build a cache whose roots are treated as
    /// rootfs-scoped. Lets existing unit tests (written before the
    /// rootfs/host split) construct a cache without reaching into
    /// private fields.
    #[cfg(test)]
    pub fn for_tests(rootfs_roots: Vec<PathBuf>) -> Self {
        Self {
            rootfs_roots,
            host_roots: Vec::new(),
            host_requested: false,
            online: None,
        }
    }

    /// Test-only helper: build a cache with explicit rootfs + host
    /// root lists. Used by tests that exercise the host-vs-rootfs
    /// provenance distinction ([`PomSource`]).
    #[cfg(test)]
    pub fn for_tests_with_host(
        rootfs_roots: Vec<PathBuf>,
        host_roots: Vec<PathBuf>,
    ) -> Self {
        Self {
            rootfs_roots,
            host_roots,
            host_requested: true,
            online: None,
        }
    }

    /// Spec 1985 (FR-008): deps.dev's managed versions for a POM absent from
    /// the tree (and the opted-in host repository).
    fn lookup_online(&self, g: &str, a: &str, v: &str) -> crate::maven_requirements::Lookup {
        match &self.online {
            Some(lookup) => lookup.lookup(g, a, v),
            None => crate::maven_requirements::Lookup::NotAsked,
        }
    }

    /// Absent POMs a failed deps.dev lookup left unresolved.
    pub fn online_failures(&self) -> usize {
        self.online.as_ref().map_or(0, |l| l.failures())
    }

    /// Total number of discovered roots (rootfs + host). Useful for
    /// log messages.
    pub fn total_roots(&self) -> usize {
        self.rootfs_roots.len() + self.host_roots.len()
    }

    /// Feature 009: accessor for rootfs-scoped `.m2` roots. Used by
    /// the deep-JAR walker that finds shade-relocated JARs inside
    /// `.m2/repository/<g>/<a>/<v>/<a>-<v>.jar` paths (which exceed
    /// the general-purpose [`walk_for_maven`] depth cap and live
    /// under dotdirs the general walker skips).
    pub fn rootfs_roots(&self) -> &[PathBuf] {
        &self.rootfs_roots
    }

    /// Iterate every discovered root: the scanned tree's first, then the
    /// host's (spec 1985: the tree's own JAR is hashed, as `read_pom`
    /// prefers the tree's POM). Used by [`read_artifact_hash`]. POM reads
    /// use [`read_pom`] directly so they can track provenance via
    /// [`PomSource`].
    /// Read `<root>/<group-as-path>/<artifact>/<version>/<artifact>-<version>.pom`
    /// from the first cache root that has it. Walks `rootfs_roots`
    /// first so scanned-image bytes win when the same coord is
    /// cached in both places; falls back to `host_roots` for
    /// parent-chain / BOM resolution.
    ///
    /// Returns `None` when no cache has the artefact or IO fails,
    /// otherwise `Some((bytes, source))` where `source` identifies
    /// whether the bytes came from the scanned rootfs or the
    /// operator's host cache. Callers that only consume bytes for
    /// resolution (parent-POM merging, `${...}` interpolation) can
    /// ignore `source`; callers that EMIT components on the fetched
    /// coord MUST gate emission on `source == PomSource::Rootfs` so
    /// host-cache contents don't leak into the scanned-image SBOM.
    pub fn read_pom(
        &self,
        group: &str,
        artifact: &str,
        version: &str,
    ) -> Option<(Vec<u8>, PomSource)> {
        if self.total_roots() == 0 {
            return None;
        }
        let group_path = group.replace('.', "/");
        let relative =
            format!("{group_path}/{artifact}/{version}/{artifact}-{version}.pom");
        for root in &self.rootfs_roots {
            let path = root.join(&relative);
            if let Ok(bytes) = std::fs::read(&path) {
                return Some((bytes, PomSource::Rootfs));
            }
        }
        for root in &self.host_roots {
            let path = root.join(&relative);
            if let Ok(bytes) = std::fs::read(&path) {
                return Some((bytes, PomSource::Host));
            }
        }
        None
    }

    /// Read the strongest available SHA sidecar for a given Maven
    /// artifact from the M2 cache. Maven Central publishes
    /// `<artifact>-<version>.jar.sha1` for every artifact, plus
    /// optional `.sha256` and `.sha512` for newer releases. Each
    /// sidecar holds a single line of lowercase hex, optionally
    /// followed by whitespace and the original filename — we strip
    /// the filename and keep only the hex token.
    ///
    /// Probes algorithms in strongest-first order
    /// (sha512 → sha256 → sha1) and takes the FIRST hit; no hashes when no
    /// root holds a sidecar or the JAR.
    ///
    /// Spec 1986 (#2117, research R7): the hashes, and the repository and
    /// repository-relative JAR path that supplied them. The sidecar and the
    /// JAR's own SHA-256 come from one root: the first that holds the JAR,
    /// else the first that holds a sidecar. Before, a sidecar in one root
    /// could be paired with another root's JAR.
    pub fn read_artifact_hashes(&self, group: &str, artifact: &str, version: &str) -> ArtifactHashes {
        let group_path = group.replace('.', "/");
        let base = format!("{group_path}/{artifact}/{version}/{artifact}-{version}.jar");
        let roots = || {
            self.rootfs_roots
                .iter()
                .map(|r| (r.as_path(), RootKind::Tree))
                .chain(self.host_roots.iter().map(|r| (r.as_path(), RootKind::Host)))
        };
        let mut out = ArtifactHashes { hashes: Vec::new(), root: None, path: base.clone() };
        if self.total_roots() == 0 {
            return out;
        }
        for (root, kind) in roots() {
            let jar_path = root.join(&base);
            // Always compute a SHA-256 of the JAR itself when it exists in
            // this cache root. Maven Central sidecars are usually SHA-1
            // only; the computed digest is what lifts sbomqs
            // `comp_with_strong_checksums` out of 0/10.
            if jar_path.is_file() {
                out.hashes.extend(read_sidecar(&jar_path));
                out.hashes.extend(compute_archive_sha256(&jar_path));
                out.root = Some(kind);
                return out;
            }
        }
        for (root, kind) in roots() {
            if let Some(hash) = read_sidecar(&root.join(&base)) {
                out.hashes.push(hash);
                out.root = Some(kind);
                return out;
            }
        }
        out
    }

    /// Walk every `.pom` file under the rootfs-scoped cache roots and
    /// extract `(group, artifact, version)` from the path structure:
    ///   `<root>/<group-as-path>/<artifact>/<version>/<artifact>-<version>.pom`
    ///
    /// This is the "unconditional cache walk" that closes the gap where
    /// a scan finds no scanned `pom.xml` and no packed-JAR `META-INF/maven/`
    /// metadata — trivy walks the whole `.m2/repository/` tree for
    /// exactly this case. The returned coords are deduplicated and
    /// ordered as discovered.
    ///
    /// Host-scoped roots (`$HOME/.m2`, `$M2_REPO`, `$MAVEN_HOME`) are
    /// intentionally skipped: they belong to the invoker, not the scan
    /// target. Walking them would leak the dev's unrelated cache
    /// contents into every scan.
    ///
    /// Stops emitting new coords once `cap` distinct `.pom` files have
    /// been visited across all rootfs roots; a `warn` log fires when
    /// truncation happens so users know the output is bounded.
    /// I/O errors on individual directory entries are silently skipped
    /// so a single unreadable subtree doesn't abort the whole walk.
    pub fn walk_rootfs_poms(
        &self,
        cap: usize,
    ) -> Vec<(String, String, String)> {
        if self.rootfs_roots.is_empty() || cap == 0 {
            return Vec::new();
        }
        let mut seen: HashSet<(String, String, String)> = HashSet::new();
        let mut out: Vec<(String, String, String)> = Vec::new();
        let mut files_visited: usize = 0;
        let mut truncated = false;

        'roots: for root in &self.rootfs_roots {
            // Manual stack-based walker mirroring `scan_fs/walker.rs`.
            // Using `walkdir` would pull a new transitive dep; the
            // std-library form is short enough to inline.
            let mut stack: Vec<PathBuf> = vec![root.clone()];
            while let Some(dir) = stack.pop() {
                let entries = match std::fs::read_dir(&dir) {
                    Ok(it) => it,
                    Err(_) => continue,
                };
                for entry in entries.flatten() {
                    let path = entry.path();
                    let ft = match entry.file_type() {
                        Ok(t) => t,
                        Err(_) => continue,
                    };
                    if ft.is_dir() {
                        stack.push(path);
                        continue;
                    }
                    if !ft.is_file() {
                        continue;
                    }
                    // Cheap extension check before we do the path
                    // arithmetic: skip non-.pom files immediately.
                    let is_pom = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("pom"))
                        .unwrap_or(false);
                    if !is_pom {
                        continue;
                    }
                    files_visited += 1;
                    if files_visited > cap {
                        truncated = true;
                        break 'roots;
                    }
                    if let Some(coord) = coord_from_m2_path(root, &path) {
                        if seen.insert(coord.clone()) {
                            tracing::debug!(
                                target: "waybill::scan_fs::package_db::maven",
                                group = %coord.0,
                                artifact = %coord.1,
                                version = %coord.2,
                                "maven cache walk seed",
                            );
                            out.push(coord);
                        }
                    }
                }
            }
        }

        if truncated {
            tracing::warn!(
                target: "waybill::scan_fs::package_db::maven",
                cap,
                visited = files_visited,
                seeds = out.len(),
                "maven cache walk truncated — .m2 cache has more .pom files than the safety cap; some coords will not be emitted",
            );
        }
        out
    }

    /// Check whether the rootfs `.m2/repository/` cache has a JAR
    /// artifact for `(group, artifact, version)` — `<artifact>-<version>.jar`
    /// sitting in the same directory as the coord's `.pom`.
    ///
    /// Used by the M1 artifact-presence gate for the common case
    /// where a real Maven cache ships POM + JAR side by side: the
    /// `find_maven_artifacts` walker skips hidden directories like
    /// `.m2/` so those JARs aren't in the `jar_meta`-backed coord
    /// index, but they ARE distributable artifacts on the scanned
    /// filesystem. Only rootfs roots are consulted — host caches
    /// stay excluded per the dual-SBOM principle.
    /// Spec 1985 (FR-011, R8): the JAR of `group:artifact:version` in a local
    /// repository inside the scanned tree, when there is one.
    pub fn rootfs_jar_path(&self, group: &str, artifact: &str, version: &str) -> Option<PathBuf> {
        let relative = format!("{}/{artifact}/{version}/{artifact}-{version}.jar", group.replace('.', "/"));
        self.rootfs_roots.iter().map(|root| root.join(&relative)).find(|p| p.is_file())
    }

    pub fn has_rootfs_jar(&self, group: &str, artifact: &str, version: &str) -> bool {
        if self.rootfs_roots.is_empty() {
            return false;
        }
        let group_path = group.replace('.', "/");
        let relative = format!("{group_path}/{artifact}/{version}/{artifact}-{version}.jar");
        for root in &self.rootfs_roots {
            if root.join(&relative).is_file() {
                return true;
            }
        }
        false
    }
}

/// Parse `(group, artifact, version)` from a Maven repo path of the
/// shape `<root>/<g1>/<g2>/.../<artifact>/<version>/<artifact>-<version>.pom`.
///
/// The group is the path segments between `root` and `<artifact>`,
/// joined with `.`. The filename must be `<artifact>-<version>.pom`
/// (sanity-checks group/artifact/version consistency between path and
/// filename — a sibling `<artifact>-<version>-sources.pom` or
/// `maven-metadata.xml` would fail this check and be silently
/// skipped).
///
/// Returns `None` for any path that doesn't fit the Maven layout.
fn coord_from_m2_path(root: &Path, pom_path: &Path) -> Option<(String, String, String)> {
    let rel = pom_path.strip_prefix(root).ok()?;
    let segments: Vec<&str> = rel
        .iter()
        .filter_map(|s| s.to_str())
        .collect();
    // Need at least group/<artifact>/<version>/<file>, and the group
    // must carry at least one segment (no artifact at the repo root).
    if segments.len() < 4 {
        return None;
    }
    let file_name = segments.last()?;
    let version = segments[segments.len() - 2];
    let artifact = segments[segments.len() - 3];
    let group_parts = &segments[..segments.len() - 3];
    if group_parts.is_empty() || artifact.is_empty() || version.is_empty() {
        return None;
    }
    let expected_file = format!("{artifact}-{version}.pom");
    if *file_name != expected_file.as_str() {
        return None;
    }
    let group = group_parts.join(".");
    if group.is_empty() {
        return None;
    }
    Some((group, artifact.to_string(), version.to_string()))
}

/// Probe the three sidecar extensions in strongest-first order at
/// `<jar_base_path>.{sha512,sha256,sha1}`. Returns the first parsed
/// `ContentHash`. `jar_base_path` is the JAR's full path (NOT the
/// JAR contents) — sidecars live alongside it.
pub fn read_sidecar(
    jar_base_path: &Path,
) -> Option<waybill_common::types::hash::ContentHash> {
    use waybill_common::types::hash::{ContentHash, HashAlgorithm};
    let candidates = [
        ("sha512", HashAlgorithm::Sha512),
        ("sha256", HashAlgorithm::Sha256),
        ("sha1", HashAlgorithm::Sha1),
    ];
    for (ext, alg) in candidates {
        let sidecar_path = jar_base_path.with_extension(format!(
            "{}.{ext}",
            jar_base_path.extension().and_then(|s| s.to_str()).unwrap_or("jar")
        ));
        if let Ok(text) = std::fs::read_to_string(&sidecar_path) {
            // Maven sidecar format: hex digest, optionally followed by
            // whitespace + filename ("abc123  myartifact.jar").
            let token = text.split_whitespace().next().unwrap_or("");
            if token.is_empty() {
                continue;
            }
            if let Ok(hash) = ContentHash::with_algorithm(alg, token) {
                return Some(hash);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// pom.xml parser
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct PomXmlDocument {
    pub self_coord: Option<(String, String, String)>, // (groupId, artifactId, version)
    pub parent_coord: Option<(String, String, String)>,
    pub properties: HashMap<String, String>,
    pub dependencies: Vec<PomDependency>,
    /// `<dependencyManagement>/<dependencies>/<dependency>` entries.
    /// Maven uses these to declare versions for deps that child
    /// POMs reference without an inline `<version>`. BOM imports
    /// (`<type>pom</type><scope>import</scope>`) also live here.
    pub dependency_management: Vec<PomDependency>,
    /// Raw `<project>/<artifactId>` element value, even when the POM
    /// lacks a `<groupId>` or `<version>` (both of which may be
    /// inherited from `<parent>`). `self_coord` is only populated
    /// when groupId AND artifactId are both present; this field is
    /// populated whenever artifactId is present, so sidecar readers
    /// can apply parent-inheritance themselves. Feature 007 US1. See
    /// also `self_version` for the parallel `<version>` inheritance
    /// gap (milestone 092).
    pub self_artifact_id: Option<String>,
    /// Raw `<project>/<version>` element value, even when the POM
    /// lacks a project-level `<groupId>` (which forces `self_coord =
    /// None` because `self_coord` requires all three project-level
    /// GAV components). Populated whenever the parser observed a
    /// project-level `<version>` element, parallel to
    /// `self_artifact_id`. Sidecar readers prefer this over
    /// `parent_coord.2` when emitting main-module entries so the
    /// project's own version takes precedence over the parent POM's
    /// version. Milestone 092 / FR-001.
    pub self_version: Option<String>,
    /// `<project>/<modules>/<module>` element values — relative
    /// subdirectories pointing at child POMs in a multi-module
    /// reactor build. Each `<module>` value is a directory path
    /// (e.g., `module-a`, `submodules/foo`) that contains a child
    /// `pom.xml`. Milestone 070 uses this for FR-002 reactor
    /// traversal (per-submodule main-module emission).
    pub modules: Vec<String>,
    /// Milestone 131 US2b — `<project>/<licenses>/<license>/<name>`
    /// element values, in document order. Each entry is the raw
    /// declared name string (e.g. `"Apache License 2.0"`,
    /// `"MIT"`, `"BSD-3-Clause"`). Downstream consumers canonicalize
    /// via `SpdxExpression::try_canonical` and fall back to skipping
    /// unrecognized names. Used by the milestone-130 nested-JAR
    /// walker to backfill license metadata on `pkg:maven` components
    /// whose pom.xml lives inside a fat JAR's `BOOT-INF/lib/<dep>.jar`.
    pub licenses: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct PomDependency {
    pub group_id: String,
    pub artifact_id: String,
    pub version: Option<String>,
    pub scope: Option<String>,
    /// `<type>` element on the dep. Used to distinguish BOM imports
    /// (`<type>pom</type><scope>import</scope>`) from regular deps.
    /// `None` means the element was absent (Maven default is `jar`).
    pub dep_type: Option<String>,
    /// Milestone 184 US1 — `<optional>` child element on the dep.
    /// POM 4.0.0 semantic: `true` means the dep is used at compile
    /// time by this artifact but is NOT transitively exposed to
    /// consumers. Feeds `pom_dep_to_entry`'s classifier to emit
    /// `LifecycleScope::Optional` + `waybill:optional-derivation
    /// = "maven-optional-element"` when the dep's `<scope>` is
    /// runtime-default (compile / runtime / system / import /
    /// absent). Test / provided scopes win over Optional per
    /// Decision 2. Defaults to `false` when `<optional>` is absent
    /// or its text is not `"true"` (case-insensitive parse).
    pub optional: bool,
    /// Spec 1982 (#2088): the id of the profile that declares this
    /// dependency, when that profile is not active by default. Such a
    /// dependency applies only when the profile is activated, so it is scoped
    /// as `<optional>` is, with C122 `maven-profile`. `None` for the project's
    /// own dependencies and an active-by-default profile's.
    pub profile: Option<String>,
}

/// Spec 1982 (#2088): a `<profile>` as `parse_pom_xml` reads it, held until it
/// closes and is folded in (active by default) or tagged (any other).
#[derive(Default)]
struct PomProfile {
    id: String,
    active_by_default: bool,
    dependencies: Vec<PomDependency>,
    dependency_management: Vec<PomDependency>,
    properties: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MavenVersion {
    Resolved(String),
    Placeholder(String), // raw `${...}` text
}

/// Milestone 116 — extract `<finalName>` value for a specific plugin
/// (`maven-shade-plugin` or `maven-jar-plugin`) from a POM. Returns the
/// raw finalName value if found inside that plugin's `<configuration>`
/// block, `None` otherwise. Event-driven traversal with a tag stack +
/// per-plugin scoping; doesn't require extending `PomXmlDocument`.
fn extract_pom_plugin_final_name(bytes: &[u8], plugin_artifact_id: &str) -> Option<String> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_reader(bytes);
    reader.trim_text(true);
    let mut buf = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut current_plugin_artifact: Option<String> = None;
    let mut text_target: Option<&'static str> = None;
    let mut found_artifact_text: Option<String> = None;
    let mut found_final_name: Option<String> = None;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let local = std::str::from_utf8(e.local_name().as_ref())
                    .ok()
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                stack.push(local.clone());
                // Enter a new <plugin> block — reset the per-plugin state.
                if local == "plugin" {
                    current_plugin_artifact = None;
                    found_final_name = None;
                }
                // Are we positioned to capture the <artifactId> text of
                // the current <plugin>? The path is
                // .../plugin/artifactId; we cheaply check the parent.
                if local == "artifactId"
                    && stack.len() >= 2
                    && stack[stack.len() - 2] == "plugin"
                {
                    text_target = Some("artifact");
                } else if local == "finalName"
                    && stack
                        .iter()
                        .rev()
                        .skip(1)
                        .any(|t| t == "configuration")
                {
                    text_target = Some("finalName");
                }
            }
            Ok(Event::Text(t)) => {
                if let Some(target) = text_target.take() {
                    if let Ok(s) = t.unescape() {
                        match target {
                            "artifact" => found_artifact_text = Some(s.to_string()),
                            "finalName" => found_final_name = Some(s.to_string()),
                            _ => {}
                        }
                    }
                }
            }
            Ok(Event::End(e)) => {
                let local = std::str::from_utf8(e.local_name().as_ref())
                    .ok()
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                stack.pop();
                text_target = None;
                if local == "plugin" {
                    if let (Some(art), Some(fname)) =
                        (&current_plugin_artifact, &found_final_name)
                    {
                        if art == plugin_artifact_id {
                            return Some(fname.clone());
                        }
                    }
                    // Also handle the case where artifactId text closed
                    // inside the plugin block — we move it into current_
                    // plugin_artifact on the artifactId End event.
                }
                if local == "artifactId"
                    && stack.last().map(String::as_str) == Some("plugin")
                {
                    current_plugin_artifact = found_artifact_text.take();
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    None
}

/// Parse `pom.xml` bytes with quick-xml. Event-driven traversal — we
/// keep a stack of element names and collect textual content inside
/// the ones we care about.
pub fn parse_pom_xml(bytes: &[u8]) -> PomXmlDocument {
    use quick_xml::events::Event;
    use quick_xml::Reader;

    let mut reader = Reader::from_reader(bytes);
    reader.trim_text(true);

    let mut doc = PomXmlDocument::default();
    let mut stack: Vec<String> = Vec::new();
    let mut current_text = String::new();
    // Current in-progress data during traversal.
    let mut self_g: Option<String> = None;
    let mut self_a: Option<String> = None;
    let mut self_v: Option<String> = None;
    let mut parent_g: Option<String> = None;
    let mut parent_a: Option<String> = None;
    let mut parent_v: Option<String> = None;
    let mut dep_g: Option<String> = None;
    let mut dep_a: Option<String> = None;
    let mut dep_v: Option<String> = None;
    let mut dep_scope: Option<String> = None;
    let mut dep_type: Option<String> = None;
    // Milestone 184 US1 — `<optional>` child element of `<dependency>`.
    // Extracted per the `dep_type` pattern. Converted to `bool` when
    // the `<dependency>` block closes (`.eq_ignore_ascii_case("true")`).
    let mut dep_optional: Option<String> = None;
    // Milestone 131 US2b — `<project>/<licenses>/<license>/<name>`.
    let mut license_name: Option<String> = None;
    // Spec 1982 (#2088): the profile being read, and the active-by-default
    // ones, folded in after the loop so they win over the project's own
    // properties and managed entries wherever those appear in the file.
    let mut profile: Option<PomProfile> = None;
    let mut active_profiles: Vec<PomProfile> = Vec::new();

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                stack.push(name);
                current_text.clear();
            }
            Ok(Event::End(_)) => {
                let popped = stack.pop().unwrap_or_default();
                let parent = stack.last().cloned().unwrap_or_default();
                let grand = stack.iter().rev().nth(1).cloned().unwrap_or_default();
                // project/{groupId,artifactId,version}
                if parent == "project" {
                    match popped.as_str() {
                        "groupId" => self_g = Some(current_text.clone()),
                        "artifactId" => self_a = Some(current_text.clone()),
                        "version" => self_v = Some(current_text.clone()),
                        _ => {}
                    }
                }
                // project/parent/{groupId,artifactId,version}
                if parent == "parent" && grand == "project" {
                    match popped.as_str() {
                        "groupId" => parent_g = Some(current_text.clone()),
                        "artifactId" => parent_a = Some(current_text.clone()),
                        "version" => parent_v = Some(current_text.clone()),
                        _ => {}
                    }
                }
                // project/properties/<key>  — content is the value.
                if parent == "properties" && grand == "project" {
                    doc.properties
                        .insert(popped.clone(), current_text.clone());
                }
                // Spec 1982 (#2088): project/profiles/profile/{id,
                // activation/activeByDefault, properties/<key>}.
                if parent == "profile" && popped == "id" {
                    profile.get_or_insert_with(PomProfile::default).id = current_text.trim().to_string();
                }
                if popped == "activeByDefault" && parent == "activation" && grand == "profile" {
                    profile.get_or_insert_with(PomProfile::default).active_by_default =
                        current_text.trim().eq_ignore_ascii_case("true");
                }
                if parent == "properties" && grand == "profile" {
                    profile
                        .get_or_insert_with(PomProfile::default)
                        .properties
                        .push((popped.clone(), current_text.clone()));
                }
                if popped == "profile" && parent == "profiles" {
                    if let Some(p) = profile.take() {
                        if p.active_by_default {
                            active_profiles.push(p);
                        } else {
                            for mut d in p.dependencies {
                                d.profile = Some(p.id.clone());
                                doc.dependencies.push(d);
                            }
                        }
                    }
                }
                // project/modules/module — relative path to a child
                // POM in a multi-module reactor. Milestone 070 FR-002.
                if popped == "module" && parent == "modules" && grand == "project" {
                    let trimmed = current_text.trim();
                    if !trimmed.is_empty() {
                        doc.modules.push(trimmed.to_string());
                    }
                }
                // project/dependencies/dependency/{groupId,artifactId,version,scope,type}
                // ALSO fires for project/dependencyManagement/dependencies/dependency/...
                // — same structure inside the <dependency> element in both cases.
                if parent == "dependency" {
                    match popped.as_str() {
                        "groupId" => dep_g = Some(current_text.clone()),
                        "artifactId" => dep_a = Some(current_text.clone()),
                        "version" => dep_v = Some(current_text.clone()),
                        "scope" => dep_scope = Some(current_text.clone()),
                        "type" => dep_type = Some(current_text.clone()),
                        // Milestone 184 US1 — <optional> child element.
                        "optional" => dep_optional = Some(current_text.clone()),
                        _ => {}
                    }
                }
                // Milestone 131 US2b — project/licenses/license/name.
                // Other license sub-elements (`<url>`, `<distribution>`,
                // `<comments>`) are ignored — only the canonical name
                // string flows into the SBOM `licenses[]` field via
                // `SpdxExpression::try_canonical` downstream.
                if popped == "name" && parent == "license" && grand == "licenses" {
                    let trimmed = current_text.trim();
                    if !trimmed.is_empty() {
                        license_name = Some(trimmed.to_string());
                    }
                }
                if popped == "license" && parent == "licenses" {
                    if let Some(n) = license_name.take() {
                        doc.licenses.push(n);
                    }
                }
                if popped == "dependency" {
                    // At this point `stack` is one of:
                    //   [..., project, dependencies]                      → regular dep
                    //   [..., project, dependencyManagement, dependencies]→ managed dep
                    // We route to the right list based on `stack[-2]`.
                    let inside_dep_mgmt = stack
                        .iter()
                        .rev()
                        .nth(1)
                        .map(|s| s == "dependencyManagement")
                        .unwrap_or(false);
                    if let (Some(g), Some(a)) = (dep_g.take(), dep_a.take()) {
                        // Milestone 184 US1 — parse the <optional> text.
                        // POM 4.0.0 spec: literal `"true"` (case-
                        // insensitive) is the truthy sentinel; any
                        // other value (including whitespace, empty
                        // string, or `"false"`) resolves to false.
                        let optional = dep_optional
                            .take()
                            .map(|v| v.trim().eq_ignore_ascii_case("true"))
                            .unwrap_or(false);
                        let entry = PomDependency {
                            group_id: g,
                            artifact_id: a,
                            version: dep_v.take(),
                            scope: dep_scope.take(),
                            dep_type: dep_type.take(),
                            optional,
                            profile: None,
                        };
                        // Spec 1982 (#2088): a plugin's dependencies are the
                        // build's classpath, not the project's, so `entry` is
                        // dropped; a profile's wait for `</profile>`.
                        if stack.iter().any(|s| s == "plugin") {
                            drop(entry);
                        } else if stack.iter().any(|s| s == "profile") {
                            let p = profile.get_or_insert_with(PomProfile::default);
                            if inside_dep_mgmt {
                                p.dependency_management.push(entry);
                            } else {
                                p.dependencies.push(entry);
                            }
                        } else if inside_dep_mgmt {
                            doc.dependency_management.push(entry);
                        } else {
                            doc.dependencies.push(entry);
                        }
                    } else {
                        dep_v = None;
                        dep_scope = None;
                        dep_type = None;
                        // Milestone 184 US1 — reset alongside other
                        // per-dep fields when the `<dependency>` block
                        // is malformed (missing groupId or artifactId).
                        dep_optional = None;
                    }
                }
                current_text.clear();
            }
            Ok(Event::Text(t)) => {
                if let Ok(s) = t.unescape() {
                    current_text.push_str(&s);
                }
            }
            Ok(Event::CData(t)) => {
                current_text.push_str(&String::from_utf8_lossy(&t));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        buf.clear();
    }

    // Spec 1982 (#2088): an active-by-default profile is the project's own,
    // and wins over the project's properties and managed entries, as Maven's
    // profile injection does (managed entries are inserted last-wins).
    for p in active_profiles {
        doc.dependencies.extend(p.dependencies);
        doc.dependency_management.extend(p.dependency_management);
        doc.properties.extend(p.properties);
    }

    if let (Some(g), Some(a)) = (self_g.clone(), self_a.clone()) {
        // version may be inherited from parent when omitted on project
        let v = self_v.clone().or_else(|| parent_v.clone()).unwrap_or_default();
        doc.self_coord = Some((g, a, v));
    }
    // Always expose the raw artifactId when present — sidecar readers
    // need it even when self_coord is None (child POM relying on
    // parent for groupId). Feature 007 US1.
    doc.self_artifact_id = self_a.clone();
    // Always expose the raw project-level <version> when present, even
    // when self_coord is None (child POM omitting <groupId> — inherited
    // from <parent>). Without this, the project's own version is
    // discarded for any pom with <parent> + omitted project-level
    // <groupId>, and sidecar readers fall back to parent's version.
    // Milestone 092 / FR-001.
    doc.self_version = self_v.clone();
    if let (Some(g), Some(a), Some(v)) = (parent_g, parent_a, parent_v) {
        doc.parent_coord = Some((g, a, v));
    }
    doc
}

/// Resolve `${name}`-style property references in a Maven value. Handles
/// two common cases: `${project.version}` (use the POM's self version)
/// and `${user.property}` (look up in the POM's `<properties>` block).
/// Returns `Resolved(...)` when the placeholder is replaced successfully,
/// `Placeholder(...)` otherwise.
pub fn resolve_maven_property(
    raw: &str,
    doc: &PomXmlDocument,
) -> MavenVersion {
    if !raw.contains("${") {
        return MavenVersion::Resolved(raw.to_string());
    }
    let mut result = raw.to_string();
    while let Some(open) = result.find("${") {
        let Some(close) = result[open..].find('}') else {
            break;
        };
        let close_abs = open + close;
        let key = &result[open + 2..close_abs];
        let replacement = match key {
            // Milestone 092: fall back to `self_version` when
            // `self_coord` is None (project-level <groupId> omitted,
            // inherited from <parent>). Skip self_version if it's a
            // placeholder (would be circular for a pom with
            // `<version>${project.version}</version>`). See research.md §1.
            "project.version" => doc
                .self_coord
                .as_ref()
                .map(|(_, _, v)| v.clone())
                .filter(|v| !v.contains("${"))
                .or_else(|| {
                    doc.self_version
                        .as_ref()
                        .filter(|v| !v.contains("${"))
                        .cloned()
                })
                // Issue #856. A reactor module that omits its own
                // `<version>` inherits the parent's, and Maven resolves
                // `${project.version}` to that inherited value. Modules
                // that write `<version>${project.version}</version>`
                // explicitly — guice's extensions do — are the same case
                // wearing a circular-looking hat: the two clauses above
                // correctly refuse it, and without this fallback the
                // module's own siblings resolve to `@unknown`.
                .or_else(|| {
                    doc.parent_coord
                        .as_ref()
                        .map(|(_, _, v)| v.clone())
                        .filter(|v| !v.contains("${"))
                }),
            "project.groupId" => doc
                .self_coord
                .as_ref()
                .map(|(g, _, _)| g.clone())
                // Same inheritance rule: an omitted `<groupId>` comes
                // from the parent.
                .or_else(|| doc.parent_coord.as_ref().map(|(g, _, _)| g.clone())),
            // Spec 1981: as above, `self_coord` is absent when the group is
            // inherited; the POM's own `<artifactId>` still names it.
            "project.artifactId" => doc
                .self_coord
                .as_ref()
                .map(|(_, a, _)| a.clone())
                .or_else(|| doc.self_artifact_id.clone()),
            other => doc.properties.get(other).cloned(),
        };
        let Some(value) = replacement else {
            // Can't resolve this placeholder — leave raw text for
            // caller to treat as `Placeholder`.
            return MavenVersion::Placeholder(raw.to_string());
        };
        result.replace_range(open..=close_abs, &value);
    }
    MavenVersion::Resolved(result)
}

/// Spec 1981 (#2070): the POM's own coordinate with Maven's inheritance
/// applied. `self_coord` needs all three project-level elements, so a module
/// that inherits its `<groupId>` (or `<version>`) from `<parent>` has none,
/// and `${project.groupId}` resolved to nothing in the effective-POM paths
/// while [`resolve_maven_property`] already fell back to the parent.
pub fn effective_self_coord(doc: &PomXmlDocument) -> Option<(String, String, String)> {
    if let Some(c) = &doc.self_coord {
        return Some(c.clone());
    }
    let parent = doc.parent_coord.as_ref()?;
    let artifact = doc.self_artifact_id.clone()?;
    let version = doc
        .self_version
        .clone()
        .filter(|v| !v.contains("${"))
        .unwrap_or_else(|| parent.2.clone());
    Some((parent.0.clone(), artifact, version))
}

/// Spec 1981 (FR-001): a dependency's group and artifact, expanded by the
/// rules its version already follows. `None` when either is empty or still
/// holds a `${…}` placeholder: such a coordinate is recorded as unread
/// (C341), never emitted or looked up (FR-002).
pub fn resolved_dep_coord(dep: &PomDependency, doc: &PomXmlDocument) -> Option<(String, String)> {
    let expand = |raw: &str| match resolve_maven_property(raw, doc) {
        MavenVersion::Resolved(v) if !v.is_empty() && !v.contains("${") => Some(v),
        _ => None,
    };
    Some((expand(&dep.group_id)?, expand(&dep.artifact_id)?))
}

// ---------------------------------------------------------------------------
// Effective-POM computation (parent-chain walker)
// ---------------------------------------------------------------------------

/// A POM merged with everything inherited from its `<parent>` chain:
/// every `<properties>` entry (child wins) and every
/// `<dependencyManagement>` version (child wins, BOM imports
/// flattened). Callers resolve dep versions through this rather than
/// the raw `PomXmlDocument` so POMs like guava's or jackson-databind's
/// — which declare deps with no inline version or with a `${...}`
/// placeholder defined upstream — produce the right edges.
/// Spec 1985 (R6): where a managed version or scope came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManagementSource {
    /// A POM in the scanned tree, or in a local repository inside it.
    Tree,
    /// A POM in the host's local repository (`--maven-host-repository`), by
    /// its path relative to the repository root.
    HostRepository { pom: String },
    /// deps.dev's `:requirements` for a parent or BOM absent from the tree,
    /// `group:artifact:version`.
    DepsDev { parent: String },
}

/// Spec 1986 (#2117): which kind of repository supplied an artifact's hashes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootKind {
    /// A repository inside the scanned tree.
    Tree,
    /// The host's local repository (`--maven-host-repository`).
    Host,
}

/// Spec 1986 (#2117, research R7): an artifact's hashes and where they came
/// from.
#[derive(Clone, Debug)]
pub struct ArtifactHashes {
    pub hashes: Vec<waybill_common::types::hash::ContentHash>,
    /// `None` when no root holds the JAR or a sidecar.
    pub root: Option<RootKind>,
    /// The JAR's path relative to the repository root, `g/a/v/a-v.jar`.
    pub path: String,
}

impl ArtifactHashes {
    /// The C345 element for hashes the host's repository supplied.
    fn host_record(&self) -> Option<ManagementRecord> {
        (self.root == Some(RootKind::Host) && !self.hashes.is_empty())
            .then(|| ("host-repository".to_string(), self.path.clone(), "hashes"))
    }
}


/// Spec 1985 (FR-013): what became of a parent absent from the tree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LookupOutcome {
    #[default]
    NotAsked,
    /// deps.dev answered 404.
    Unknown,
    /// deps.dev failed, or the lookup was off after an earlier failure.
    Failed,
}

/// Spec 1985 (R6, C345): the records of a managed version or scope that
/// came from outside the tree. Spec 1986 (research R7): one per source, so a
/// scope decided by another source than the version is kept, not dropped.
fn management_record(version: Option<&ManagementSource>, scope: Option<&ManagementSource>) -> Vec<ManagementRecord> {
    let named = |s: &ManagementSource| match s {
        ManagementSource::Tree => None,
        ManagementSource::HostRepository { pom } => Some(("host-repository".to_string(), pom.clone())),
        ManagementSource::DepsDev { parent } => Some(("deps.dev".to_string(), parent.clone())),
    };
    let mut out = Vec::new();
    if let Some((source, from)) = version.and_then(named) {
        out.push((source, from, "version"));
    }
    if let Some((source, from)) = scope.and_then(named) {
        out.push((source, from, "scope"));
    }
    out
}

/// Spec 1985 (FR-013): why a parent's managed versions are unknown.
fn missing_parent_reason(parent: &(String, String, String), host_read: bool, lookup: LookupOutcome) -> String {
    let (g, a, v) = parent;
    let host = if host_read { ", nor in the host's local repository" } else { "" };
    let deps_dev = match lookup {
        LookupOutcome::NotAsked => "deps.dev was not asked",
        LookupOutcome::Unknown => "deps.dev does not know it",
        LookupOutcome::Failed => "the deps.dev lookup failed",
    };
    format!(
        "no <version> in pom.xml; managed versions beyond {g}:{a}:{v} are unknown \
         (the parent POM is not in the scan root{host}; {deps_dev})"
    )
}

/// Spec 1986 (#2116, research R6): why the versions absent imported BOMs
/// would manage are unknown, as `missing_parent_reason` says it for a parent.
/// Several are named in declaration order, with the first one's outcome.
fn missing_bom_reason(boms: &[((String, String, String), LookupOutcome)], host_read: bool) -> String {
    let named: Vec<String> = boms.iter().map(|((g, a, v), _)| format!("{g}:{a}:{v}")).collect();
    let (what, is) = if named.len() == 1 { ("the imported BOM", "the BOM is") } else { ("the imported BOMs", "the BOMs are") };
    let host = if host_read { ", nor in the host's local repository" } else { "" };
    let deps_dev = match boms.first().map(|(_, o)| *o).unwrap_or_default() {
        LookupOutcome::NotAsked => "deps.dev was not asked",
        LookupOutcome::Unknown => "deps.dev does not know it",
        LookupOutcome::Failed => "the deps.dev lookup failed",
    };
    format!(
        "no <version> in pom.xml; managed versions from {what} {} are unknown ({is} not in the scan root{host}; {deps_dev})",
        named.join(", ")
    )
}

/// Spec 1985 (R5): merge deps.dev's answer for an absent POM, which comes
/// already flattened, beneath what the POM itself and nearer ones manage.
fn merge_online_answer(
    answer: crate::maven_requirements::RequirementsAnswer,
    from: String,
    properties: &mut HashMap<String, String>,
    dependency_management: &mut HashMap<(String, String), String>,
    managed_scopes: &mut HashMap<(String, String), String>,
    version_sources: &mut HashMap<(String, String), ManagementSource>,
    scope_sources: &mut HashMap<(String, String), ManagementSource>,
) {
    use std::collections::hash_map::Entry;
    let source = ManagementSource::DepsDev { parent: from };
    for (k, v) in answer.properties {
        properties.entry(k).or_insert(v);
    }
    for (key, version, scope) in answer.managed {
        if let Some(scope) = scope {
            if let Entry::Vacant(slot) = managed_scopes.entry(key.clone()) {
                slot.insert(scope);
                scope_sources.insert(key.clone(), source.clone());
            }
        }
        if let Entry::Vacant(slot) = dependency_management.entry(key.clone()) {
            slot.insert(version);
            version_sources.insert(key, source.clone());
        }
    }
}

/// A POM's path in a Maven repository layout.
fn repository_pom_path(g: &str, a: &str, v: &str) -> String {
    format!("{}/{a}/{v}/{a}-{v}.pom", g.replace('.', "/"))
}

/// A source learned through `via`: a POM's own entries (`Tree`) take the
/// source of the fetch that found that POM; a deeper label is kept.
fn relabel(source: Option<&ManagementSource>, via: Option<&ManagementSource>) -> ManagementSource {
    match (source, via) {
        (Some(s), _) if *s != ManagementSource::Tree => s.clone(),
        (_, Some(v)) => v.clone(),
        _ => ManagementSource::Tree,
    }
}

#[derive(Clone, Debug)]
pub struct EffectivePom {
    pub doc: PomXmlDocument,
    /// Merged properties. Includes `${project.*}` + any values
    /// contributed by the parent chain.
    pub properties: HashMap<String, String>,
    /// `(group, artifact) → version` from every `<dependencyManagement>`
    /// entry reachable through the parent chain (including BOM
    /// imports). Pre-substituted: values that referenced properties
    /// in their original POMs already had those properties resolved
    /// before insertion here.
    pub dependency_management: HashMap<(String, String), String>,
    /// Spec 1982 (#2095): `(group, artifact) → scope` from the same entries,
    /// by the same precedence. A scope-only entry counts; `import` never does.
    pub managed_scopes: HashMap<(String, String), String>,
    /// Spec 1982 (FR-003): the first parent in the chain that is neither in
    /// the POM store nor in a local repository; `None` when the chain
    /// completes. Managed versions above it are unknown.
    pub missing_parent: Option<(String, String, String)>,
    /// Spec 1985 (R6): where each `dependency_management` and
    /// `managed_scopes` entry came from, by the same precedence.
    pub version_sources: HashMap<(String, String), ManagementSource>,
    pub scope_sources: HashMap<(String, String), ManagementSource>,
    /// Spec 1985 (FR-013): what became of `missing_parent`.
    pub missing_parent_lookup: LookupOutcome,
    /// Spec 1986 (#2116, research R6): imported BOMs neither the tree nor
    /// deps.dev supplied, with what became of each, in declaration order,
    /// the parent chain's and imported BOMs' own included. Versions they
    /// would manage are unknown.
    pub missing_boms: Vec<((String, String, String), LookupOutcome)>,
}

/// In-memory store of raw POM bytes keyed by `"group:artifact:version"`.
/// Used so `build_effective_pom` can look up parents without
/// re-reading them from disk. The outer `read()` builds it once per
/// scan from (a) JAR-embedded pom.xml files and (b) on-demand
/// lookups from the M2 cache.
pub type PomStore = HashMap<String, Vec<u8>>;

/// Memoization cache for `build_effective_pom` results, keyed on the
/// POM's self coord `"group:artifact:version"`. A parent referenced
/// by dozens of siblings is parsed + merged once.
pub type EffectivePomMemo = HashMap<String, EffectivePom>;

fn coord_key(g: &str, a: &str, v: &str) -> String {
    format!("{g}:{a}:{v}")
}

/// Spec 1982 (#2087): the key an in-tree POM is stored under for parent
/// lookup, its effective coordinates. `None` when a part is empty.
fn in_tree_store_key(doc: &PomXmlDocument) -> Option<String> {
    let (g, a, v) = effective_self_coord(doc)?;
    (!g.is_empty() && !a.is_empty() && !v.is_empty()).then(|| coord_key(&g, &a, &v))
}

/// Fetch POM bytes: prefer the in-memory store (JAR-embedded /
/// previously-read), fall back to the on-disk M2 cache.
/// Fetch POM bytes for `(g, a, v)` from the in-memory
/// JAR-embedded-pom store, falling back to on-disk `.m2/repository/`
/// caches. Returns `(bytes, source)` so emission sites can gate on
/// [`PomSource::Rootfs`]; resolution-only callers ignore `source`.
///
/// `PomStore` hits are always `Rootfs` — the store is populated
/// exclusively from JAR files discovered in the scanned rootfs
/// (see `walk_jar_maven_meta` + the `jar_meta.pom_xml_bytes`
/// population loop in `read_with_claims`).
fn fetch_pom_bytes(
    store: &PomStore,
    cache: &MavenRepoCache,
    g: &str,
    a: &str,
    v: &str,
) -> Option<(Vec<u8>, PomSource)> {
    if let Some(bytes) = store.get(&coord_key(g, a, v)) {
        return Some((bytes.clone(), PomSource::Rootfs));
    }
    cache.read_pom(g, a, v)
}

/// Resolve a raw value against an explicit properties map + optional
/// self-coord (for `${project.*}`). Unlike [`resolve_maven_property`]
/// this doesn't take the whole `PomXmlDocument` — effective-pom
/// callers have pre-merged properties to substitute against.
fn resolve_with_properties(
    raw: &str,
    properties: &HashMap<String, String>,
    self_coord: Option<&(String, String, String)>,
) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    if !raw.contains("${") {
        return Some(raw.to_string());
    }
    let mut result = raw.to_string();
    // Cap iterations to catch pathological `${foo}`-expands-to-`${foo}`
    // loops; real POMs don't nest more than a handful of levels deep.
    for _ in 0..16 {
        let Some(open) = result.find("${") else {
            break;
        };
        let Some(close) = result[open..].find('}') else {
            break;
        };
        let close_abs = open + close;
        let key = &result[open + 2..close_abs];
        let replacement = match key {
            "project.version" => self_coord.map(|(_, _, v)| v.clone()),
            "project.groupId" => self_coord.map(|(g, _, _)| g.clone()),
            "project.artifactId" => self_coord.map(|(_, a, _)| a.clone()),
            other => properties.get(other).cloned(),
        };
        let value = replacement?;
        result.replace_range(open..=close_abs, &value);
    }
    if result.contains("${") {
        return None;
    }
    Some(result)
}

/// Build the effective POM for `doc` by walking its `<parent>` chain,
/// merging every ancestor's `<properties>` and `<dependencyManagement>`
/// (child wins). BOM imports in `<dependencyManagement>` are flattened:
/// when an entry has `<type>pom</type><scope>import</scope>`, fetch
/// that BOM's effective POM and merge ITS `dependency_management`
/// into ours.
///
/// `seen` guards against pathological parent cycles. `memo` short-
/// circuits revisits of the same coord (parent POMs are typically
/// referenced by many siblings).
pub fn build_effective_pom(
    doc: PomXmlDocument,
    cache: &MavenRepoCache,
    store: &PomStore,
    seen: &mut HashSet<String>,
    memo: &mut EffectivePomMemo,
) -> EffectivePom {
    if let Some(ref coord) = doc.self_coord {
        let key = coord_key(&coord.0, &coord.1, &coord.2);
        if let Some(cached) = memo.get(&key) {
            return cached.clone();
        }
    }

    // Seed with the POM's own contributions.
    let mut properties = doc.properties.clone();
    let mut dependency_management: HashMap<(String, String), String> = HashMap::new();
    let mut managed_scopes: HashMap<(String, String), String> = HashMap::new();
    let mut version_sources: HashMap<(String, String), ManagementSource> = HashMap::new();
    let mut scope_sources: HashMap<(String, String), ManagementSource> = HashMap::new();
    for entry in &doc.dependency_management {
        // Skip BOM-import entries at this pass — they're handled in
        // a dedicated pass below after property substitution.
        if is_bom_import(entry) {
            continue;
        }
        // Spec 1981: keyed on the expanded coordinate, the key
        // `resolve_dep_version` looks up with; a managed entry written
        // `${project.groupId}:x` never matched before.
        let key = resolved_dep_coord(entry, &doc)
            .unwrap_or_else(|| (entry.group_id.clone(), entry.artifact_id.clone()));
        // Spec 1982 (#2095): the managed scope too, with or without a version.
        if let Some(scope) = entry.scope.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "import") {
            managed_scopes.insert(key.clone(), scope.to_string());
            scope_sources.insert(key.clone(), ManagementSource::Tree);
        }
        if let Some(ref v) = entry.version {
            dependency_management.insert(key.clone(), v.clone());
            version_sources.insert(key, ManagementSource::Tree);
        }
    }

    // Merge the parent chain (child wins on collision).
    let mut missing_parent = None;
    let mut missing_parent_lookup = LookupOutcome::NotAsked;
    let mut missing_boms: Vec<((String, String, String), LookupOutcome)> = Vec::new();
    if let Some((pg, pa, pv)) = doc.parent_coord.clone() {
        let parent_key = coord_key(&pg, &pa, &pv);
        if seen.insert(parent_key.clone()) {
            // Parent-POM fetch is resolution-only (used to inherit
            // `<properties>` and `<dependencyManagement>` for
            // `${project.version}`-style interpolation); the parent
            // coord itself is not emitted as a component from here,
            // so we can consume parent bytes from either rootfs or
            // host without violating the artifact-SBOM principle.
            if let Some((bytes, source)) = fetch_pom_bytes(store, cache, &pg, &pa, &pv) {
                let parent_doc = parse_pom_xml(&bytes);
                let parent_eff = build_effective_pom(parent_doc, cache, store, seen, memo);
                // Spec 1985 (R6): a parent read from the host's repository
                // labels what it contributes.
                let via = matches!(source, PomSource::Host)
                    .then(|| ManagementSource::HostRepository { pom: repository_pom_path(&pg, &pa, &pv) });
                for (k, v) in parent_eff.properties {
                    properties.entry(k).or_insert(v);
                }
                for (k, v) in parent_eff.dependency_management {
                    if let std::collections::hash_map::Entry::Vacant(slot) = dependency_management.entry(k.clone()) {
                        slot.insert(v);
                        version_sources.insert(k.clone(), relabel(parent_eff.version_sources.get(&k), via.as_ref()));
                    }
                }
                for (k, v) in parent_eff.managed_scopes {
                    if let std::collections::hash_map::Entry::Vacant(slot) = managed_scopes.entry(k.clone()) {
                        slot.insert(v);
                        scope_sources.insert(k.clone(), relabel(parent_eff.scope_sources.get(&k), via.as_ref()));
                    }
                }
                missing_parent = parent_eff.missing_parent;
                missing_parent_lookup = parent_eff.missing_parent_lookup;
                missing_boms.extend(parent_eff.missing_boms);
            } else {
                use crate::maven_requirements::Lookup;
                // Spec 1985 (FR-008, FR-013): online, deps.dev; otherwise, or
                // when it cannot say, the chain stops here and C151 says why.
                let outcome = match cache.lookup_online(&pg, &pa, &pv) {
                    Lookup::Answer(answer) => {
                        merge_online_answer(
                            answer,
                            format!("{pg}:{pa}:{pv}"),
                            &mut properties,
                            &mut dependency_management,
                            &mut managed_scopes,
                            &mut version_sources,
                            &mut scope_sources,
                        );
                        None
                    }
                    Lookup::NotAsked => Some(LookupOutcome::NotAsked),
                    Lookup::Unknown => Some(LookupOutcome::Unknown),
                    Lookup::Failed => Some(LookupOutcome::Failed),
                };
                if let Some(outcome) = outcome {
                    tracing::debug!(
                        target: "waybill::scan_fs::package_db::maven",
                        group = %pg,
                        artifact = %pa,
                        version = %pv,
                        "parent POM not in cache — effective POM will lack inherited properties",
                    );
                    missing_parent = Some((pg.clone(), pa.clone(), pv.clone()));
                    missing_parent_lookup = outcome;
                }
            }
            seen.remove(&parent_key);
        }
    }

    // BOM imports: each `<dependencyManagement>` entry with
    // <type>pom</type><scope>import</scope> contributes the imported
    // POM's entire <dependencyManagement> to ours. Property-substitute
    // the BOM coord first (its version is often a `${...}` placeholder).
    for entry in &doc.dependency_management {
        if !is_bom_import(entry) {
            continue;
        }
        let Some(ref raw_v) = entry.version else {
            continue;
        };
        let Some(bom_g) = resolve_with_properties(
            &entry.group_id,
            &properties,
            effective_self_coord(&doc).as_ref(),
        ) else {
            continue;
        };
        let Some(bom_v) = resolve_with_properties(
            raw_v,
            &properties,
            effective_self_coord(&doc).as_ref(),
        ) else {
            continue;
        };
        let bom_key = coord_key(&bom_g, &entry.artifact_id, &bom_v);
        if !seen.insert(bom_key.clone()) {
            continue;
        }
        // BOM-import fetch is resolution-only (imported POMs
        // contribute `<dependencyManagement>` entries used to pin
        // transitive versions); the imported coord is not emitted
        // as a component from here, so host-sourced bytes are fine.
        if let Some((bytes, source)) =
            fetch_pom_bytes(store, cache, &bom_g, &entry.artifact_id, &bom_v)
        {
            let bom_doc = parse_pom_xml(&bytes);
            let bom_eff = build_effective_pom(bom_doc, cache, store, seen, memo);
            let via = matches!(source, PomSource::Host).then(|| ManagementSource::HostRepository {
                pom: repository_pom_path(&bom_g, &entry.artifact_id, &bom_v),
            });
            for (k, v) in bom_eff.dependency_management {
                // Child (current POM) wins over BOM imports — BOM
                // entries only fill gaps, matching Maven's rule that
                // declared <dependencyManagement> beats imported.
                if let std::collections::hash_map::Entry::Vacant(slot) = dependency_management.entry(k.clone()) {
                    slot.insert(v);
                    version_sources.insert(k.clone(), relabel(bom_eff.version_sources.get(&k), via.as_ref()));
                }
            }
            for (k, v) in bom_eff.managed_scopes {
                if let std::collections::hash_map::Entry::Vacant(slot) = managed_scopes.entry(k.clone()) {
                    slot.insert(v);
                    scope_sources.insert(k.clone(), relabel(bom_eff.scope_sources.get(&k), via.as_ref()));
                }
            }
            missing_boms.extend(bom_eff.missing_boms);
        } else {
            use crate::maven_requirements::Lookup;
            // Spec 1985 (FR-008): an imported BOM is resolved as a parent is.
            // Spec 1986 (#2116): when it cannot be, it is recorded as a
            // parent is, so C151 can say which BOM and why.
            let outcome = match cache.lookup_online(&bom_g, &entry.artifact_id, &bom_v) {
                Lookup::Answer(answer) => {
                    merge_online_answer(
                        answer,
                        format!("{bom_g}:{}:{bom_v}", entry.artifact_id),
                        &mut properties,
                        &mut dependency_management,
                        &mut managed_scopes,
                        &mut version_sources,
                        &mut scope_sources,
                    );
                    None
                }
                Lookup::NotAsked => Some(LookupOutcome::NotAsked),
                Lookup::Unknown => Some(LookupOutcome::Unknown),
                Lookup::Failed => Some(LookupOutcome::Failed),
            };
            if let Some(outcome) = outcome {
                tracing::debug!(
                    target: "waybill::scan_fs::package_db::maven",
                    group = %bom_g,
                    artifact = %entry.artifact_id,
                    version = %bom_v,
                    "BOM import POM not in cache",
                );
                missing_boms.push(((bom_g.clone(), entry.artifact_id.clone(), bom_v.clone()), outcome));
            }
        }
        seen.remove(&bom_key);
    }

    // Post-resolve the dependencyManagement versions against the
    // merged properties — many managed versions reference `${foo}`
    // defined in the parent chain.
    let mut resolved_dep_mgmt: HashMap<(String, String), String> = HashMap::new();
    for (key, raw_v) in dependency_management {
        match resolve_with_properties(&raw_v, &properties, effective_self_coord(&doc).as_ref()) {
            Some(v) => {
                resolved_dep_mgmt.insert(key, v);
            }
            None => {
                // Leave unresolvable entries out — callers will fall
                // through to None and drop the edge silently.
            }
        }
    }

    let result = EffectivePom {
        doc,
        properties,
        dependency_management: resolved_dep_mgmt,
        managed_scopes,
        missing_parent,
        version_sources,
        scope_sources,
        missing_parent_lookup,
        missing_boms,
    };
    if let Some(ref coord) = result.doc.self_coord {
        let key = coord_key(&coord.0, &coord.1, &coord.2);
        memo.insert(key, result.clone());
    }
    result
}

/// Spec 1982 (#2095): a declaration's scope as Maven's model builder gives it,
/// its own `<scope>`, else the scope managed for its coordinate. The managed
/// entry is merged in before the default `compile` is injected
/// (`ModelMerger.mergeDependency_Scope`, `DefaultModelNormalizer`).
fn effective_scope<'a>(dep: &'a PomDependency, effective: Option<&'a EffectivePom>) -> Option<&'a str> {
    if let Some(own) = dep.scope.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        return Some(own);
    }
    let eff = effective?;
    let key = (resolve_dep_group(dep, eff)?, resolve_dep_artifact(dep, eff)?);
    eff.managed_scopes.get(&key).map(String::as_str)
}

/// A `<dependency>` entry is a BOM import when it has
/// `<type>pom</type><scope>import</scope>`. Matches the Maven spec.
fn is_bom_import(dep: &PomDependency) -> bool {
    matches!(dep.dep_type.as_deref(), Some("pom"))
        && matches!(dep.scope.as_deref(), Some("import"))
}

/// Resolve a dep's concrete group using the effective POM's merged
/// properties. Returns `None` when the groupId contains an unresolvable
/// placeholder.
/// Spec 1981: a dependency's artifactId through the effective POM, as
/// [`resolve_dep_group`] resolves its group. `None` while a placeholder
/// remains, so no cache walk, managed lookup or edge uses the raw text.
pub fn resolve_dep_artifact(dep: &PomDependency, eff: &EffectivePom) -> Option<String> {
    resolve_with_properties(&dep.artifact_id, &eff.properties, effective_self_coord(&eff.doc).as_ref())
        .filter(|s| !s.is_empty())
}

pub fn resolve_dep_group(dep: &PomDependency, eff: &EffectivePom) -> Option<String> {
    resolve_with_properties(
        &dep.group_id,
        &eff.properties,
        effective_self_coord(&eff.doc).as_ref(),
    )
    .filter(|s| !s.is_empty())
}

/// Resolve a dep's concrete version by:
///   1. Substituting properties into the inline `<version>` (if any),
///   2. Falling back to the effective `<dependencyManagement>` entry
///      for `(group, artifact)`.
///
/// Returns `None` when both paths fail — caller drops the edge.
pub fn resolve_dep_version(dep: &PomDependency, eff: &EffectivePom) -> Option<String> {
    if let Some(ref raw) = dep.version {
        if let Some(v) = resolve_with_properties(raw, &eff.properties, effective_self_coord(&eff.doc).as_ref())
        {
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    // Need the resolved group to key into dep_management.
    let group = resolve_dep_group(dep, eff)?;
    let artifact = resolve_dep_artifact(dep, eff)?;
    eff.dependency_management.get(&(group, artifact)).cloned()
}

// ---------------------------------------------------------------------------
// JAR archive walker
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct PomProperties {
    pub group_id: String,
    pub artifact_id: String,
    pub version: String,
}

/// Parse a `pom.properties` file body. Format: Java properties file
/// with `key=value` lines, UTF-8.
///
/// Returns `None` when `version` is empty or still contains an
/// unresolved `${...}` placeholder — some RPM-packaged Maven JARs ship
/// with the build-time property substitution never applied, which would
/// otherwise yield garbage PURLs like `pkg:maven/g/a@` or
/// `pkg:maven/g/a@${project.version}`. The pom.xml path already guards
/// placeholders via `resolve_maven_property` (see `pom_dep_to_entry`);
/// this mirrors that behavior for the pom.properties path.
pub fn parse_pom_properties(text: &str) -> Option<PomProperties> {
    let mut g = None;
    let mut a = None;
    let mut v = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, val)) = line.split_once('=') {
            match k.trim() {
                "groupId" => g = Some(val.trim().to_string()),
                "artifactId" => a = Some(val.trim().to_string()),
                "version" => v = Some(val.trim().to_string()),
                _ => {}
            }
        }
    }
    let version = v?;
    if version.is_empty() || version.contains("${") {
        tracing::debug!(
            target: "waybill::scan_fs::package_db::maven",
            version = %version,
            "pom.properties has empty or unresolved placeholder version, skipping"
        );
        return None;
    }
    // Spec 1981 (FR-015): nor a placeholder group or artifact.
    let (group_id, artifact_id) = (g?, a?);
    if group_id.contains("${") || artifact_id.contains("${") {
        tracing::debug!(target: "waybill::scan_fs::package_db::maven", %group_id, %artifact_id, "pom.properties has an unresolved placeholder coordinate, skipping");
        return None;
    }
    Some(PomProperties { group_id, artifact_id, version })
}

/// Every Maven-metadata artefact waybill can extract from one entry
/// inside a JAR: the identity (`pom.properties`) and, when present, the
/// full pom.xml declaring that artefact's own `<dependencies>`. Fat /
/// shaded JARs yield one of these per vendored artefact.
#[derive(Clone, Debug)]
pub struct EmbeddedMavenMeta {
    pub coord: PomProperties,
    /// Deps declared in the embedded `META-INF/maven/<g>/<a>/pom.xml`
    /// when present, else empty. Provides the edge topology for the
    /// tree-walker; actual edge targets are resolved against the
    /// disk-observed coord index (same JAR scan) so versions always
    /// reflect what's on disk.
    pub declared_deps: Vec<PomDependency>,
    /// Raw bytes of the embedded pom.xml. `None` when only
    /// pom.properties was present. Feeds the unified POM store so
    /// parent-chain walks can resolve through JAR-shipped parents
    /// even when they aren't in the M2 cache.
    pub pom_xml_bytes: Option<Vec<u8>>,
    /// SHA-512/256/1 sidecar hash for this JAR, when present
    /// alongside the JAR on disk. `None` for fat JAR vendored
    /// artefacts (which don't have their own sidecar). Sidecar
    /// reads happen in [`walk_jar_maven_meta`] using
    /// [`read_sidecar`]. Plumbed onto `entry.hashes` via
    /// [`jar_pom_to_entry`].
    pub sidecar_hash: Option<waybill_common::types::hash::ContentHash>,
    /// SHA-256 of the JAR archive itself, computed by streaming the
    /// file during the walk. Present on the primary coord of any
    /// readable JAR; `None` for vendored fat-JAR sub-coords and
    /// unreadable files. Coexists with `sidecar_hash` so consumers
    /// can pick the strongest algorithm (sbomqs grades SHA-256+ as
    /// strong, SHA-1 as weak — Maven Central sidecars are usually
    /// SHA-1 only, so this is the primary source of strong hashes
    /// for Maven components).
    pub archive_sha256: Option<waybill_common::types::hash::ContentHash>,
    /// `true` when this coord is the JAR's own identity
    /// (`<artifactId>-<version>.jar` matches the archive stem). In a
    /// shade-plugin fat-jar, exactly one coord is primary (the project
    /// itself) and the rest are vendored children. Drives CDX 1.6
    /// `component.components[]` nesting at emission time: primary ==
    /// parent, non-primary == children with `parent_purl` set.
    pub is_primary: bool,
    /// Milestone 130 US2 nested-JAR recursion: optional
    /// already-constructed annotations the walker assembled at
    /// discovery time. Always empty for top-level (outer-JAR)
    /// `META-INF/maven/` entries — those keep the alpha.48 byte-
    /// identical emission path. For entries discovered inside a
    /// `.jar`/`.war`/`.ear` ENTRY of the outer archive (Spring Boot
    /// `BOOT-INF/lib/<dep>.jar` and similar fat-JAR shapes), this
    /// carries:
    ///
    /// - `waybill:source-mechanism = "maven-jar-nested"`
    /// - `waybill:source-files = "<outer-path>!<inner-path>!..."`
    ///   in the JAR-URL `!`-separator convention (FR-016)
    ///
    /// Consumed by `jar_pom_to_entry` to flow into the emitted
    /// `PackageDbEntry.extra_annotations`. Top-level entries leave
    /// this empty and the existing emission path is byte-identical
    /// pre-130.
    pub extra_annotations: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Crack open `archive_path` and return every `META-INF/maven/<g>/<a>/`
/// metadata block we can parse. The block is represented by
/// [`EmbeddedMavenMeta`]: at minimum the `pom.properties` coord, plus
/// the embedded `pom.xml`'s `<dependencies>` list when that file is
/// present alongside. Refuses zip-slip attempts by rejecting any
/// entry whose normalised path contains `..`.
/// Spec 1972: true when `jar_path` is `<root>/target/<file>.jar`, the
/// build output of a project at the scan root (`<project>/target/
/// <artifactId>-<version>.jar` is Maven's default). A JAR under a nested
/// project's `target/` is that project's, not the scan's.
pub fn jar_is_root_target_output(jar_path: &Path, root: &Path) -> bool {
    let Some(dir) = jar_path.parent() else {
        return false;
    };
    if dir.file_name().is_none_or(|n| n != "target") {
        return false;
    }
    let Some(project) = dir.parent() else {
        return false;
    };
    // The walker may hand over the canonical path of a root given another
    // way (`/var` and `/private/var` on macOS).
    project == root
        || matches!(
            (std::fs::canonicalize(project), std::fs::canonicalize(root)),
            (Ok(a), Ok(b)) if a == b
        )
}

/// Feature 008 US3: true when `jar_path`'s filename stem (minus the
/// `.jar` suffix) equals `<artifact_id>-<version>`. Maven's default
/// packaging convention produces exactly this naming. A dependency
/// JAR placed into a `target/` directory wouldn't match both
/// predicates at once unless it was literally rebuilt there — which
/// would make it a legitimate scan subject anyway.
pub fn jar_stem_matches_coord(jar_path: &Path, coord: &PomProperties) -> bool {
    let Some(name) = jar_path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let Some(stem) = name.strip_suffix(".jar") else {
        return false;
    };
    let expected = format!("{}-{}", coord.artifact_id, coord.version);
    stem == expected
}

/// Feature 009: walk every `.jar` under a MavenRepoCache's
/// rootfs-scoped roots, without the depth cap / dotdir skip that
/// `walk_for_maven` applies. `.m2/repository/` is a dotdir that
/// `walk_for_maven` skips outright, and its JARs live at depth 8+
/// (`<repo>/<g-parts>/<a>/<v>/<a>-<v>.jar`) which exceeds
/// [`MAX_PROJECT_ROOT_DEPTH`]. Needed so shade-relocated JARs
/// inside `.m2` (e.g. `surefire-shared-utils-3.2.2.jar`) get their
/// `META-INF/DEPENDENCIES` read.
// SAFETY (milestone-054 walker audit): symlink-loop protection
// comes from `entry.file_type()` (lstat-equivalent — does NOT
// dereference symlinks). `ft.is_dir()` is false for any symlinked
// directory, so the iterative stack-walker cannot follow a symlink
// loop. No visited-set needed. Per FR-001 audit rubric option (b).
fn walk_m2_jars(repo_cache: &MavenRepoCache) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for root in repo_cache.rootfs_roots() {
        let mut stack: Vec<PathBuf> = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            let entries = match std::fs::read_dir(&dir) {
                Ok(it) => it,
                Err(_) => continue,
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let ft = match entry.file_type() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                if ft.is_dir() {
                    stack.push(path);
                    continue;
                }
                if !ft.is_file() {
                    continue;
                }
                let is_jar = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("jar"))
                    .unwrap_or(false);
                if is_jar {
                    out.push(path);
                }
            }
        }
    }
    out
}

/// Feature 009: read the bytes of a single named entry inside a JAR
/// (a zip archive). Returns `None` on open failure, missing entry,
/// read error, or entries exceeding [`MAX_JAR_ENTRY_BYTES`].
pub fn read_jar_entry_bytes(archive_path: &Path, entry_name: &str) -> Option<Vec<u8>> {
    let file = std::fs::File::open(archive_path).ok()?;
    let mut zip = zip::ZipArchive::new(file).ok()?;
    let mut entry = zip.by_name(entry_name).ok()?;
    if entry.size() > MAX_JAR_ENTRY_BYTES {
        return None;
    }
    use std::io::Read;
    let mut buf = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut buf).ok()?;
    Some(buf)
}

// ---------------------------------------------------------------------------
// Feature 009: Shade-relocation ancestor emission
// ---------------------------------------------------------------------------

/// Feature 009: one parsed entry from a JAR's `META-INF/DEPENDENCIES`
/// file (Apache Maven Dependency Plugin's `dependency:list` output
/// format). Represents one ancestor coord whose bytecode was
/// shade-relocated into the enclosing JAR.
#[derive(Clone, Debug)]
pub struct ShadeAncestor {
    pub group_id: String,
    pub artifact_id: String,
    pub classifier: Option<String>,
    pub version: String,
    pub license: Option<SpdxExpression>,
}

/// Feature 009: parse a JAR's `META-INF/DEPENDENCIES` file body and
/// return one `ShadeAncestor` per successfully-parsed coord entry.
///
/// Format (Apache Maven Dependency Plugin `dependency:list` output):
///
/// ```text
///   - Apache Commons Compress (https://commons.apache.org/...) org.apache.commons:commons-compress:jar:1.23.0
///     License: Apache-2.0  (https://www.apache.org/licenses/LICENSE-2.0.txt)
/// ```
///
/// Parse strategy: line-based, no regex dependency. Detect coord
/// lines by `- ` prefix (after trim) + `:jar:` or `:jar:<cls>:`
/// anchor in the LAST whitespace-separated token. After each coord,
/// look at the next non-blank line; if it starts with `License:`
/// (case-sensitive — matches Apache plugin output), extract the
/// SPDX expression via `SpdxExpression::try_canonical`. On parse
/// failure (unrecognized license, malformed coord, non-UTF-8 bytes,
/// etc.), degrade silently: skip that entry or its license — never
/// abort the broader scan.
pub fn parse_dependencies_file(bytes: &[u8]) -> Vec<ShadeAncestor> {
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };
    let mut out: Vec<ShadeAncestor> = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut idx = 0usize;
    while idx < lines.len() {
        let raw = lines[idx];
        let trimmed = raw.trim_start();
        if !trimmed.starts_with('-') {
            idx += 1;
            continue;
        }
        // The coord is the LAST whitespace-separated token on the
        // line. Skip the leading `-` and anything before the last
        // whitespace-delimited token.
        let Some(coord_raw) = trimmed.split_whitespace().next_back() else {
            idx += 1;
            continue;
        };
        let parts: Vec<&str> = coord_raw.split(':').collect();
        let ancestor_opt = match parts.as_slice() {
            [g, a, "jar", v] if !g.is_empty() && !a.is_empty() && !v.is_empty() => {
                Some((g.to_string(), a.to_string(), None::<String>, v.to_string()))
            }
            [g, a, "jar", cls, v]
                if !g.is_empty()
                    && !a.is_empty()
                    && !cls.is_empty()
                    && !v.is_empty() =>
            {
                Some((
                    g.to_string(),
                    a.to_string(),
                    Some(cls.to_string()),
                    v.to_string(),
                ))
            }
            _ => None,
        };
        let Some((group_id, artifact_id, classifier, version)) = ancestor_opt else {
            idx += 1;
            continue;
        };
        // Peek ahead to the next non-blank line for a License:
        // continuation. If the next non-blank line is another coord
        // (starts with `-` after trim) or end-of-file, no license.
        let mut license: Option<SpdxExpression> = None;
        let mut peek = idx + 1;
        while peek < lines.len() && lines[peek].trim().is_empty() {
            peek += 1;
        }
        if peek < lines.len() {
            let next_trimmed = lines[peek].trim_start();
            if let Some(rest) = next_trimmed.strip_prefix("License:") {
                // Strip trailing "(url)" parenthetical, if any, then
                // trim. The Apache plugin's format puts the URL in
                // parens after the SPDX ID.
                let mut candidate = rest.trim();
                if let Some(paren_start) = candidate.rfind('(') {
                    candidate = candidate[..paren_start].trim();
                }
                match SpdxExpression::try_canonical(candidate) {
                    Ok(expr) => license = Some(expr),
                    Err(_) => {
                        tracing::warn!(
                            target: "waybill::scan_fs::package_db::maven",
                            raw_license = %candidate,
                            "shade-relocation license not parseable"
                        );
                    }
                }
            }
        }
        out.push(ShadeAncestor {
            group_id,
            artifact_id,
            classifier,
            version,
            license,
        });
        idx += 1;
    }
    out
}

/// Feature 009 refinement (spec FR-002b): filter parsed
/// `ShadeAncestor` entries down to those whose bytecode is actually
/// present in `jar_path`. Many JARs embed `META-INF/DEPENDENCIES`
/// as a declared-transitive manifest without being fat-jars —
/// maven-dependency-plugin emits it into any JAR it's configured
/// on. Emitting those ancestors would claim bytecode presence that
/// isn't there, producing false positives for vulnerability
/// scanners matching against waybill's output.
///
/// Detection: (1) enumerate every `.class` path in the JAR once;
/// (2) for each ancestor, check for bytecode evidence — an UNSHADED
/// hit is any class at the ancestor's original group path
/// (`org.apache.commons.compress` → any class starting with
/// `org/apache/commons/compress/`), only trusted when the ancestor's
/// group namespace is disjoint from the enclosing JAR's primary
/// group_id (otherwise we cannot distinguish ancestor bytecode from
/// the primary's own classes that live under the same reactor
/// namespace — e.g., `maven-surefire-common` has classes at
/// `org/apache/maven/surefire/...` but so do its sibling artifacts
/// `surefire-api`, `surefire-booter`, etc.); a SHADED hit is any
/// class whose path contains the ancestor's DISTINCTIVE leaf
/// group-segment wrapped in slashes (e.g., `/compress/`, `/lang3/`,
/// `/qdox/`). (3) Generic-leaf guard: a leaf from [`GENERIC_SHADE_LEAVES`]
///    (`io`, `api`, `util`, `core`, etc.) isn't specific enough
///    for (b) — too many unrelated classes match. For such
///    ancestors, ONLY the UNSHADED check applies.
///
/// Returns the filtered subset. DEBUG-logs ancestors that fail the
/// check so operators can verify.
pub fn filter_ancestors_by_bytecode_presence(
    jar_path: &Path,
    primary_group_id: &str,
    ancestors: Vec<ShadeAncestor>,
) -> Vec<ShadeAncestor> {
    let class_paths = collect_class_paths(jar_path);
    if class_paths.is_empty() {
        if !ancestors.is_empty() {
            tracing::debug!(
                target: "waybill::scan_fs::package_db::maven",
                jar = %jar_path.display(),
                ancestor_count = ancestors.len(),
                "shade-relocation: JAR has no class files; dropping all ancestors"
            );
        }
        return Vec::new();
    }
    let mut kept: Vec<ShadeAncestor> = Vec::with_capacity(ancestors.len());
    for ancestor in ancestors {
        if ancestor_classes_present(&ancestor, primary_group_id, &class_paths) {
            kept.push(ancestor);
        } else {
            tracing::debug!(
                target: "waybill::scan_fs::package_db::maven",
                jar = %jar_path.display(),
                group = %ancestor.group_id,
                artifact = %ancestor.artifact_id,
                version = %ancestor.version,
                "shade-relocation: ancestor bytecode absent from JAR; dropping"
            );
        }
    }
    kept
}

/// Leaf-group segments that are too generic to prove shade
/// presence via a "path contains `/LEAF/`" match alone. When an
/// ancestor's deepest group-path segment lands in this set, the
/// shade-path branch of [`ancestor_classes_present`] is skipped
/// and only the unshaded-path branch applies.
const GENERIC_SHADE_LEAVES: &[&str] = &[
    "io", "api", "util", "utils", "core", "impl", "common", "commons",
    "base", "main", "lib", "shared", "plugin", "plugins", "ext",
];

/// Open `jar_path`, enumerate every `.class` entry, return the paths.
/// Returns an empty vec on open/read failure — callers treat that as
/// "no bytecode evidence for any ancestor" (safe default).
fn collect_class_paths(jar_path: &Path) -> Vec<String> {
    let Ok(file) = std::fs::File::open(jar_path) else {
        return Vec::new();
    };
    let Ok(mut zip) = zip::ZipArchive::new(file) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::with_capacity(64);
    for i in 0..zip.len() {
        let Ok(entry) = zip.by_index(i) else {
            continue;
        };
        let name = entry.name();
        if name.ends_with(".class") {
            out.push(name.to_string());
        }
    }
    out
}

/// True when `ancestor`'s bytecode is (a) present at its original
/// group path, or (b) present at a shade-relocated path whose leaf
/// component matches a distinctive, non-generic fragment of the
/// ancestor's artifact ID. See
/// [`filter_ancestors_by_bytecode_presence`] for the motivating
/// rationale.
///
/// The shade-path fragment comes from `artifact_id.rsplit('-').next()`
/// rather than the group path's last segment. Group leaves are often
/// organization names (`commons`, `plugins`, `shared`) that are too
/// generic to prove shade presence; artifact-id trailing fragments
/// tend to be distinctive project identifiers (`compress`, `lang3`,
/// `qdox`, `asm`).
///
/// The UNSHADED check is suppressed when `ancestor` lives in the
/// same group namespace as the enclosing JAR's `primary_group_id`.
/// In that case the matching classes could equally belong to the
/// primary itself (siblings in a reactor share the group prefix),
/// so we can't treat the path hit as ancestor evidence. The shade
/// check is still evaluated — real shade relocation produces a
/// path fragment that is not on either artifact's natural layout.
fn ancestor_classes_present(
    ancestor: &ShadeAncestor,
    primary_group_id: &str,
    class_paths: &[String],
) -> bool {
    // Unshaded path: classes at the ancestor's original group path.
    // Skip when ancestor and primary share a reactor namespace —
    // same-group path hits could equally be the primary's own classes.
    if !shares_group_namespace(&ancestor.group_id, primary_group_id) {
        let group_prefix = format!("{}/", ancestor.group_id.replace('.', "/"));
        if class_paths.iter().any(|p| p.starts_with(&group_prefix)) {
            return true;
        }
    }
    // Shaded path: classes whose path contains the ancestor's
    // distinctive artifact-id trailing fragment. Skip generic
    // fragments that aren't specific enough to prove presence.
    let leaf = ancestor
        .artifact_id
        .rsplit('-')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if leaf.is_empty() || GENERIC_SHADE_LEAVES.contains(&leaf.as_str()) {
        return false;
    }
    let needle = format!("/{leaf}/");
    class_paths.iter().any(|p| p.contains(&needle))
}

/// True when two Maven group_ids occupy overlapping namespaces:
/// either one is a dotted prefix of the other (same reactor /
/// parent-child) or they are identical. Used to decide whether the
/// UNSHADED-path heuristic can distinguish ancestor bytecode from
/// the enclosing JAR's own classes.
fn shares_group_namespace(ancestor_group_id: &str, primary_group_id: &str) -> bool {
    if ancestor_group_id == primary_group_id {
        return true;
    }
    let a = format!("{ancestor_group_id}.");
    let p = format!("{primary_group_id}.");
    primary_group_id.starts_with(&a) || ancestor_group_id.starts_with(&p)
}

/// Feature 009: emit `PackageDbEntry` values for a set of parsed
/// `ShadeAncestor` entries, nested under an enclosing JAR's primary
/// coord. Applies the self-reference guard (spec FR-005) and the
/// within-JAR dedup guard (FR-006) via `seen_ancestor_keys`. Each
/// emitted entry carries `shade_relocation = Some(true)` so the CDX
/// serializer emits the `waybill:shade-relocation = true` property.
pub fn emit_shade_relocation_entries(
    ancestors: Vec<ShadeAncestor>,
    enclosing_primary: &PomProperties,
    enclosing_purl_str: &str,
    co_owned_by: Option<String>,
    source_path: &str,
    out: &mut Vec<PackageDbEntry>,
    seen_ancestor_keys: &mut HashSet<String>,
) {
    for ancestor in ancestors {
        // FR-005 self-reference guard.
        if ancestor.group_id == enclosing_primary.group_id
            && ancestor.artifact_id == enclosing_primary.artifact_id
            && ancestor.version == enclosing_primary.version
        {
            continue;
        }
        // FR-006 within-JAR dedup.
        let key = format!(
            "{}:{}:{}:{}",
            ancestor.group_id,
            ancestor.artifact_id,
            ancestor.classifier.as_deref().unwrap_or(""),
            ancestor.version,
        );
        if !seen_ancestor_keys.insert(key) {
            continue;
        }
        // Build the PURL. Maven coord goes in path; classifier (when
        // present) goes in the `?classifier=<value>` qualifier.
        let mut purl_str = format!(
            "pkg:maven/{}/{}@{}",
            encode_purl_segment(&ancestor.group_id),
            encode_purl_segment(&ancestor.artifact_id),
            encode_purl_segment(&ancestor.version),
        );
        if let Some(ref cls) = ancestor.classifier {
            purl_str.push_str("?classifier=");
            purl_str.push_str(&encode_purl_segment(cls));
        }
        let Ok(purl) = Purl::new(&purl_str) else {
            continue;
        };
        let licenses = ancestor
            .license
            .map(|l| vec![l])
            .unwrap_or_default();
        out.push(PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl,
            name: ancestor.artifact_id.clone(),
            version: ancestor.version.clone(),
            arch: None,
            source_path: source_path.to_string(),
            depends: Vec::new(),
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
            detected_go: None,
            confidence: None,
            binary_packed: None,
            raw_version: None,
            parent_purl: Some(enclosing_purl_str.to_string()),
            npm_role: None,
            co_owned_by: co_owned_by.clone(),
            hashes: Vec::new(),
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
            shade_relocation: Some(true),
            // Spec 1986 (research R2): a shade-relocation ancestor is named
            // by its relocated packages; nothing records its dependencies.
            extra_annotations: {
                let mut a = std::collections::BTreeMap::new();
                waybill_catalog::entry::DependenciesUnread::List.mark(&mut a);
                a
            },
            binary_role: None,
        });
    }
}


// walker-audit: false-positive — opens ONE caller-supplied JAR and iterates its zip entries; no directory traversal
pub fn walk_jar_maven_meta(archive_path: &Path) -> Vec<EmbeddedMavenMeta> {
    let Ok(file) = std::fs::File::open(archive_path) else {
        return Vec::new();
    };
    let Ok(mut zip) = zip::ZipArchive::new(file) else {
        return Vec::new();
    };
    // Collect pom.properties and pom.xml bodies keyed by their
    // containing directory (e.g. "META-INF/maven/com.google.guava/guava/"),
    // then pair them up at the end. A fat JAR has one directory per
    // vendored artefact.
    let mut properties_by_dir: HashMap<String, PomProperties> = HashMap::new();
    let mut pom_xml_by_dir: HashMap<String, Vec<u8>> = HashMap::new();

    for i in 0..zip.len() {
        let Ok(mut entry) = zip.by_index(i) else {
            continue;
        };
        if entry.size() > MAX_JAR_ENTRY_BYTES {
            continue;
        }
        let name = entry.name().to_string();
        // Zip-slip guard (FR-009): reject entries whose name has path
        // traversal components.
        if name.contains("..") {
            continue;
        }
        if !name.starts_with("META-INF/maven/") {
            continue;
        }
        use std::io::Read;
        if name.ends_with("/pom.properties") {
            let dir = name.trim_end_matches("pom.properties").to_string();
            let mut text = String::new();
            if entry.read_to_string(&mut text).is_err() {
                continue;
            }
            if let Some(props) = parse_pom_properties(&text) {
                properties_by_dir.insert(dir, props);
            }
        } else if name.ends_with("/pom.xml") {
            let dir = name.trim_end_matches("pom.xml").to_string();
            let mut bytes = Vec::new();
            if entry.read_to_end(&mut bytes).is_err() {
                continue;
            }
            pom_xml_by_dir.insert(dir, bytes);
        }
    }

    // The sidecar hash applies to the WHOLE jar archive, not the
    // individual vendored coords inside a fat JAR. Read it once from
    // the JAR's filesystem path and attach to whichever embedded coord
    // matches the JAR's primary coord (artifactId == jar filename
    // stem, naive but covers the common case). For fat / shaded JARs
    // with multiple vendored coords, only the primary coord gets the
    // hash — others are second-party artefacts whose hashes the
    // shader didn't record.
    let archive_sidecar = read_sidecar(archive_path);
    // Compute a SHA-256 over the JAR file itself as a strong-hash
    // complement to the sidecar. Maven Central's sidecar artefacts
    // are usually SHA-1 only; sbomqs grades SHA-1 as weak, so
    // without a computed SHA-256 every Maven component reads as
    // "no strong checksum" regardless of sidecar presence.
    let archive_sha256 = compute_archive_sha256(archive_path);
    let archive_stem = archive_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");

    let mut out = Vec::new();
    for (dir, coord) in properties_by_dir {
        let pom_xml_bytes = pom_xml_by_dir.get(&dir).cloned();
        let declared_deps = pom_xml_bytes
            .as_ref()
            .map(|bytes| parse_pom_xml(bytes).dependencies)
            .unwrap_or_default();
        // Match this coord to the JAR's filesystem name to decide
        // whether to attach the sidecar hash. Maven's standard naming
        // is `<artifactId>-<version>.jar`; if the stem starts with
        // the artifactId (or matches the artifactId+version), this
        // is the JAR's primary coord.
        let is_primary = archive_stem.starts_with(&coord.artifact_id)
            || archive_stem == format!("{}-{}", coord.artifact_id, coord.version);
        let (sidecar_hash, sha256_for_coord) = if is_primary {
            (archive_sidecar.clone(), archive_sha256.clone())
        } else {
            (None, None)
        };
        out.push(EmbeddedMavenMeta {
            coord,
            declared_deps,
            pom_xml_bytes,
            sidecar_hash,
            archive_sha256: sha256_for_coord,
            is_primary,
            extra_annotations: Default::default(),
        });
    }
    // Milestone 130 US2 — nested-JAR recursion. After the top-level
    // META-INF/maven extraction completes, walk the same JAR for
    // entries whose names end in `.jar`/`.war`/`.ear` (per clarification
    // Q2 — `.zip` excluded due to false-positive risk on maven-assembly-
    // plugin distribution archives). Each such entry's bytes are
    // extracted into memory and recursively processed for embedded
    // pom.properties.
    let outer_path_str = archive_path.to_string_lossy().into_owned();
    let mut visited: std::collections::HashSet<[u8; 32]> =
        std::collections::HashSet::new();
    let archive_sha = compute_zip_bytes_sha(archive_path);
    if let Some(sha) = archive_sha {
        visited.insert(sha);
    }
    out.extend(walk_nested_archives_in_jar_file(
        archive_path,
        &outer_path_str,
        &mut visited,
        Vec::new(),
        1, // depth = 1 inside the outer archive's children
    ));
    out
}

// --------------------------------------------------------------
// Milestone 130 US2 — nested-JAR recursion helpers.
//
// Top-level walker (`walk_jar_maven_meta` above) extracts the outer
// JAR's `META-INF/maven/.../pom.properties` entries verbatim. After
// it returns, that walker calls `walk_nested_archives_in_jar_file`
// which iterates the same outer ZIP for entries named
// `.jar`/`.war`/`.ear` (clarification Q2 — `.zip` excluded). Each
// matching entry's bytes are extracted into memory, opened via
// `zip::ZipArchive::new(Cursor::new(...))`, recursed for nested
// `pom.properties` AND further nested archives. Depth bounded at 8
// (matches milestone-128 INCLUDE_DEPTH_LIMIT). 1 GB per-archive
// decompressed-size cap (FR-014). SHA-256-keyed visited set on
// archive bytes for cycle protection (FR-013). Nested entries get
// `is_primary = false` so they bypass the outer-JAR scan-target
// heuristics + carry `waybill:source-mechanism = "maven-jar-nested"`
// + `waybill:source-files = "<outer>!<inner>!..."` annotations
// per FR-015 + FR-016.
// --------------------------------------------------------------

const NESTED_ARCHIVE_MAX_DEPTH: u8 = 8;
const NESTED_ARCHIVE_SIZE_CAP_BYTES: u64 = 1 << 30; // 1 GB per FR-014

/// SHA-256 of the file's bytes — used by `walk_nested_archives_in_jar_file`
/// to seed the visited set so cycles through the outer archive's own
/// bytes are detected. Returns a raw `[u8; 32]` (not the
/// `ContentHash` wrapper) for use as a `HashSet` key.
fn compute_zip_bytes_sha(path: &Path) -> Option<[u8; 32]> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().into())
}

/// Compute SHA-256 of an in-memory byte slice. Used by the recursive
/// walker for cycle detection on nested archive bytes.
fn compute_bytes_sha(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

/// Walk an outer JAR file on disk for `.jar`/`.war`/`.ear` ENTRIES
/// ONLY (not its own `META-INF/maven/` — that's already extracted by
/// `walk_jar_maven_meta`'s top-level loop). Each matching entry's
/// bytes are extracted into memory and recursively processed via
/// `walk_nested_archives_in_bytes`, which DOES extract meta + recurse
/// further (because at depth >=2 we're inside a vendored archive
/// whose contents were not enumerated by the top-level walker).
// walker-audit: false-positive — opens ONE caller-supplied JAR and iterates its zip entries; no directory traversal
fn walk_nested_archives_in_jar_file(
    archive_path: &Path,
    outer_path_url: &str,
    visited: &mut std::collections::HashSet<[u8; 32]>,
    _nested_stack: Vec<String>,
    depth: u8,
) -> Vec<EmbeddedMavenMeta> {
    use std::io::Read;
    if depth > NESTED_ARCHIVE_MAX_DEPTH {
        tracing::warn!(
            target: "waybill::scan_fs::package_db::maven",
            outer = %archive_path.display(),
            depth = depth,
            "nested-archive depth limit (8) reached; further nesting skipped"
        );
        return Vec::new();
    }
    let Ok(file) = std::fs::File::open(archive_path) else {
        return Vec::new();
    };
    let Ok(mut zip) = zip::ZipArchive::new(file) else {
        return Vec::new();
    };
    let mut out: Vec<EmbeddedMavenMeta> = Vec::new();
    let mut nested_archive_jobs: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..zip.len() {
        let Ok(mut entry) = zip.by_index(i) else {
            continue;
        };
        let name = entry.name().to_string();
        if name.contains("..") {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let is_nested_archive = lower.ends_with(".jar")
            || lower.ends_with(".war")
            || lower.ends_with(".ear");
        if !is_nested_archive {
            continue;
        }
        if entry.size() > NESTED_ARCHIVE_SIZE_CAP_BYTES {
            // Spec 2007 (#2156): the document says so, naming the JAR.
            waybill_catalog::catalog::losses::lost(waybill_catalog::walk_registry::ReaderId::MAVEN, archive_path, waybill_catalog::catalog::losses::Lost::Limit);
            tracing::warn!(
                target: "waybill::scan_fs::package_db::maven",
                outer = %archive_path.display(),
                nested = %name,
                declared_size = entry.size(),
                "nested archive exceeds 1 GB decompressed-size cap; skipping"
            );
            continue;
        }
        let mut buf = Vec::new();
        if entry.read_to_end(&mut buf).is_err() {
            continue;
        }
        let sha = compute_bytes_sha(&buf);
        if !visited.insert(sha) {
            continue;
        }
        nested_archive_jobs.push((name, buf));
    }
    for (entry_name, inner_bytes) in nested_archive_jobs {
        let stack = vec![entry_name];
        out.extend(walk_nested_archives_in_bytes(
            &inner_bytes,
            outer_path_url,
            visited,
            stack,
            depth + 1,
        ));
    }
    out
}

/// Walk an in-memory archive (already extracted from a parent JAR's
/// nested entry) for `META-INF/maven/` AND further-nested
/// `.jar`/`.war`/`.ear` entries. Recursive depth-bounded descent.
// walker-audit: false-positive — iterates in-memory zip entries, no filesystem traversal
fn walk_nested_archives_in_bytes(
    bytes: &[u8],
    outer_path_url: &str,
    visited: &mut std::collections::HashSet<[u8; 32]>,
    nested_stack: Vec<String>,
    depth: u8,
) -> Vec<EmbeddedMavenMeta> {
    if depth > NESTED_ARCHIVE_MAX_DEPTH {
        // Spec 2007 (#2156): the document says so, naming the JAR on disk.
        waybill_catalog::catalog::losses::lost(waybill_catalog::walk_registry::ReaderId::MAVEN, std::path::Path::new(outer_path_url), waybill_catalog::catalog::losses::Lost::Limit);
        tracing::warn!(
            target: "waybill::scan_fs::package_db::maven",
            outer = %outer_path_url,
            depth = depth,
            "nested-archive depth limit (8) reached; further nesting skipped"
        );
        return Vec::new();
    }
    let cursor = std::io::Cursor::new(bytes);
    let Ok(mut zip) = zip::ZipArchive::new(cursor) else {
        // Spec 2007 (#2156): the document says so, naming the JAR on disk.
        waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::MAVEN, std::path::Path::new(outer_path_url));
        tracing::warn!(
            target: "waybill::scan_fs::package_db::maven",
            outer = %outer_path_url,
            nested = ?nested_stack,
            "nested archive failed to parse as ZIP; skipping"
        );
        return Vec::new();
    };
    extract_nested_meta(
        &mut zip,
        outer_path_url,
        visited,
        nested_stack,
        depth,
    )
}

/// Shared inner loop: given an open `ZipArchive<R>`, extract any
/// `META-INF/maven/<g>/<a>/pom.properties` entries AS NESTED
/// EmbeddedMavenMeta and ALSO walk the same archive for
/// `.jar`/`.war`/`.ear` entries to recursively descend. Returns
/// merged results.
fn extract_nested_meta<R: std::io::Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    outer_path_url: &str,
    visited: &mut std::collections::HashSet<[u8; 32]>,
    nested_stack: Vec<String>,
    depth: u8,
) -> Vec<EmbeddedMavenMeta> {
    use std::io::Read;
    let mut out: Vec<EmbeddedMavenMeta> = Vec::new();
    let mut properties_by_dir: HashMap<String, PomProperties> = HashMap::new();
    let mut pom_xml_by_dir: HashMap<String, Vec<u8>> = HashMap::new();
    // Nested archives to descend into AFTER the meta-extraction pass.
    let mut nested_archive_jobs: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..zip.len() {
        let Ok(mut entry) = zip.by_index(i) else {
            continue;
        };
        let name = entry.name().to_string();
        if name.contains("..") {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        // Nested archive candidates (clarification Q2 — `.zip` excluded).
        let is_nested_archive = lower.ends_with(".jar")
            || lower.ends_with(".war")
            || lower.ends_with(".ear");
        if is_nested_archive {
            if entry.size() > NESTED_ARCHIVE_SIZE_CAP_BYTES {
                // Spec 2007 (#2156): the document says so, naming the JAR on disk.
                waybill_catalog::catalog::losses::lost(waybill_catalog::walk_registry::ReaderId::MAVEN, std::path::Path::new(outer_path_url), waybill_catalog::catalog::losses::Lost::Limit);
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::maven",
                    outer = %outer_path_url,
                    nested = %name,
                    declared_size = entry.size(),
                    "nested archive exceeds 1 GB decompressed-size cap; skipping"
                );
                continue;
            }
            let mut buf = Vec::with_capacity(entry.size().min(64 * 1024) as usize);
            if entry.read_to_end(&mut buf).is_err() {
                continue;
            }
            let sha = compute_bytes_sha(&buf);
            if !visited.insert(sha) {
                // Cycle detected — milestone-128 visited-set pattern.
                continue;
            }
            nested_archive_jobs.push((name, buf));
            continue;
        }
        // META-INF/maven/ extraction for THIS level.
        if entry.size() > MAX_JAR_ENTRY_BYTES {
            continue;
        }
        if !name.starts_with("META-INF/maven/") {
            continue;
        }
        if name.ends_with("/pom.properties") {
            let dir = name.trim_end_matches("pom.properties").to_string();
            let mut text = String::new();
            if entry.read_to_string(&mut text).is_err() {
                continue;
            }
            if let Some(props) = parse_pom_properties(&text) {
                properties_by_dir.insert(dir, props);
            }
        } else if name.ends_with("/pom.xml") {
            let dir = name.trim_end_matches("pom.xml").to_string();
            let mut bytes = Vec::new();
            if entry.read_to_end(&mut bytes).is_err() {
                continue;
            }
            pom_xml_by_dir.insert(dir, bytes);
        }
    }
    // Emit nested EmbeddedMavenMeta for every pom.properties pair found
    // at THIS depth level. Source-files annotation uses the JAR-URL
    // `!` separator convention.
    let mut source_files_url = outer_path_url.to_string();
    for seg in &nested_stack {
        source_files_url.push('!');
        source_files_url.push_str(seg);
    }
    for (dir, coord) in properties_by_dir {
        let pom_xml_bytes = pom_xml_by_dir.get(&dir).cloned();
        let (declared_deps, nested_licenses) = pom_xml_bytes
            .as_ref()
            .map(|bytes| {
                let parsed = parse_pom_xml(bytes);
                (parsed.dependencies, parsed.licenses)
            })
            .unwrap_or_default();
        let mut annotations: std::collections::BTreeMap<String, serde_json::Value> =
            std::collections::BTreeMap::new();
        waybill_common::types::vocab::set_source_mechanism(&mut annotations, waybill_common::types::vocab::SourceMechanism::MavenJarNested);
        // Milestone 145 US3 (Option 2b): the nested-JAR URL notation
        // (`<outer>!<inner>!...`) lives under its OWN annotation key so
        // it doesn't collide with the field-derived
        // `waybill:source-files` (which carries the rootfs-relative JAR
        // path from `c.evidence.source_file_paths` via the milestone-
        // 133 normalization pipeline). Pre-145 both stamped the same
        // key and produced per-emitter value drift on the
        // polyglot-builder-image fixture (51 audit findings).
        //
        // NOTE: `waybill:source-files` has TWO emission sources — this
        // crate's `c.evidence.source_file_paths` field (canonical) AND
        // `extra_annotations["waybill:source-files"]` (legacy, dedup'd
        // at emit time via `root_selector::is_field_owned_annotation_key`).
        // DO NOT stamp the latter from a new reader; use a distinct key
        // like `waybill:<reader>-source-url` (this one is
        // `waybill:source-files-nested-url`).
        annotations.insert(
            "waybill:source-files-nested-url".to_string(),
            serde_json::Value::String(source_files_url.clone()),
        );
        // Milestone 131 US2b: stash nested-JAR <licenses> raw names
        // for downstream `jar_pom_to_entry` consumption. JSON array of
        // strings under `waybill:nested-licenses` — consistent with the
        // milestone-130 extra_annotations plumbing pattern.
        if !nested_licenses.is_empty() {
            let json_arr = serde_json::Value::Array(
                nested_licenses
                    .into_iter()
                    .map(serde_json::Value::String)
                    .collect(),
            );
            annotations.insert("waybill:nested-licenses".to_string(), json_arr);
        }
        out.push(EmbeddedMavenMeta {
            coord,
            declared_deps,
            pom_xml_bytes,
            sidecar_hash: None,
            archive_sha256: None,
            // Nested artefacts are never the outer-JAR's primary
            // coord — they're vendored dependencies. Forcing
            // `is_primary = false` keeps them out of the
            // scan-target-suppression heuristics in the orchestrator.
            is_primary: false,
            extra_annotations: annotations,
        });
    }
    // Descend into each nested archive AFTER the same-level extraction
    // completes — keeps the visited-set ordering deterministic.
    for (entry_name, inner_bytes) in nested_archive_jobs {
        let mut child_stack = nested_stack.clone();
        child_stack.push(entry_name);
        out.extend(walk_nested_archives_in_bytes(
            &inner_bytes,
            outer_path_url,
            visited,
            child_stack,
            depth + 1,
        ));
    }
    out
}

/// Stream-hash a JAR file and return its SHA-256 wrapped as a
/// `ContentHash`. Returns `None` when the file is unreadable; the
/// walker already ignores unreadable entries upstream, but this
/// keeps the helper infallible at the call site.
fn compute_archive_sha256(
    path: &Path,
) -> Option<waybill_common::types::hash::ContentHash> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(_) => return None,
        }
    }
    let digest = format!("{:x}", hasher.finalize());
    waybill_common::types::hash::ContentHash::sha256(&digest).ok()
}


// ---------------------------------------------------------------------------
// Conversion to PackageDbEntry
// ---------------------------------------------------------------------------

fn build_maven_purl(group: &str, artifact: &str, version: &str) -> Option<Purl> {
    // purl-spec § Character encoding: all three segments are
    // percent-encoded strings. Debian-packaged Maven artifacts carry
    // versions like `1.0+dfsg` → `1.0%2Bdfsg`.
    //
    // Milestone 191 (#558): when version is empty (design-tier
    // pom.xml declaration with no resolved lockfile entry), emit
    // a versionless PURL per purl-spec canonical form — no trailing `@`.
    let purl_str = if version.is_empty() {
        format!(
            "pkg:maven/{}/{}",
            encode_purl_segment(group),
            encode_purl_segment(artifact),
        )
    } else {
        format!(
            "pkg:maven/{}/{}@{}",
            encode_purl_segment(group),
            encode_purl_segment(artifact),
            encode_purl_segment(version),
        )
    };
    Purl::new(&purl_str).ok()
}

fn pom_dep_to_entry(
    dep: &PomDependency,
    doc: &PomXmlDocument,
    source_path: &str,
    include_dev: bool,
    cache: Option<&MavenRepoCache>,
    // Issue #856 — the POM merged with its `<parent>` chain and BOM
    // imports. `None` preserves pre-#856 behaviour exactly.
    effective: Option<&EffectivePom>,
) -> Option<PackageDbEntry> {
    // Filter out test-scope when include_dev is false.
    if !include_dev && matches!(effective_scope(dep, effective), Some("test")) {
        return None;
    }
    let raw_version = dep.version.clone().unwrap_or_default();
    let interpolated = resolve_maven_property(&raw_version, doc);
    // Spec 1984 (#2091): a resolved value that names no single version (a
    // range, `RELEASE`, `LATEST`) is no version: design tier, versionless,
    // the range kept in `requirement_ranges`. `[1.4.0]` is exact, `1.4.0`.
    let mut is_range = false;
    // Spec 1985 (R6): whether the version came from `<dependencyManagement>`.
    let mut version_from_management = false;
    let (resolved_version, tier, requirement_ranges): (String, waybill_common::types::vocab::SbomTier, Vec<String>) = match interpolated {
        MavenVersion::Resolved(v) if !v.is_empty() => match waybill_catalog::version_requirement::exact(waybill_catalog::version_requirement::Grammar::Maven, &v) {
            Some(exact) => (exact, waybill_common::types::vocab::SbomTier::Source, Vec::new()),
            None => {
                is_range = true;
                (String::new(), waybill_common::types::vocab::SbomTier::Design, vec![v])
            }
        },
        other => {
            // Issue #856. An inline `<version>` is the minority case in
            // real POMs: the standard Maven idiom declares the version
            // once in `<dependencyManagement>` — on this POM, on a
            // parent, or in an imported BOM — and every `<dependency>`
            // then omits it. Interpolating `${...}` against the raw
            // document cannot see any of that, so those dependencies
            // were emitted as `@unknown` even when the version sat in
            // the same file a few lines above.
            //
            // `resolve_dep_version` reads the effective POM, which
            // already flattens the parent chain and BOM imports. Only
            // when it also comes up empty is the entry genuinely
            // unresolved and demoted to design tier.
            let managed = effective
                .and_then(|eff| resolve_dep_version(dep, eff))
                .filter(|v| !v.is_empty());
            version_from_management = managed.is_some();
            match managed {
                Some(v) => (v, waybill_common::types::vocab::SbomTier::Source, Vec::new()),
                None => {
                    let raw = match other {
                        MavenVersion::Placeholder(raw) => raw,
                        _ => raw_version.clone(),
                    };
                    // Spec 1984 (FR-012): no version is no version, not
                    // `@unknown`, and no empty requirement is recorded.
                    (String::new(), waybill_common::types::vocab::SbomTier::Design, Some(raw).filter(|r| !r.is_empty()).into_iter().collect())
                }
            }
        }
    };
    // Spec 1981 (FR-001, FR-002): the group and artifact expand as the
    // version does; one still holding `${…}` is never emitted (the caller
    // records it as unread).
    let (group_id, artifact_id) = resolved_dep_coord(dep, doc)?;
    let purl = build_maven_purl(&group_id, &artifact_id, &resolved_version)?;
    // Probe the M2 cache for a sidecar SHA hash for this coord. Empty
    // when no cache root has the artifact (common for design-tier
    // entries with placeholder versions).
    let artifact_hashes = cache.map(|c| c.read_artifact_hashes(&group_id, &artifact_id, &resolved_version));
    let hashes = artifact_hashes.as_ref().map(|h| h.hashes.clone()).unwrap_or_default();

    // Milestone 184 US1 — apply the scope-vs-optional decision matrix
    // (data-model.md §3 US1). Test / Build classifications win over
    // Optional per Decision 2 (scope-wins-over-optional); default-
    // Runtime + `<optional>true</optional>` upgrades to Optional.
    use waybill_common::resolution::LifecycleScope;
    let base_scope = lifecycle_scope_from_maven(effective_scope(dep, effective));
    // Spec 1982 (#2088): a dependency of a profile that is not active by
    // default applies only when that profile is, so it is scoped as
    // `<optional>` is.
    let conditional = dep.optional || dep.profile.is_some();
    let (lifecycle_scope, is_m184_optional) = match (base_scope, conditional) {
        // Test / Build wins over Optional — no annotation.
        (Some(LifecycleScope::Test), _) => (Some(LifecycleScope::Test), false),
        (Some(LifecycleScope::Build), _) => (Some(LifecycleScope::Build), false),
        // Runtime + optional=true → Optional (new m184 behavior).
        (Some(LifecycleScope::Runtime), true) => (Some(LifecycleScope::Optional), true),
        // Runtime + optional=false → Runtime (unchanged).
        (Some(LifecycleScope::Runtime), false) => (Some(LifecycleScope::Runtime), false),
        // Unrecognized scope + optional=true → Optional.
        (None, true) => (Some(LifecycleScope::Optional), true),
        // Unrecognized scope + optional=false → None (unchanged).
        (None, false) => (None, false),
        // Defensive fallthrough: any other LifecycleScope variant
        // returned by `lifecycle_scope_from_maven` (none exist today,
        // but this keeps the match honest against future extensions).
        (other, _) => (other, false),
    };
    let mut extra_annotations: std::collections::BTreeMap<String, serde_json::Value> =
        Default::default();
    if is_m184_optional {
        // C122 says which mechanism made it optional; a profile is the
        // condition that outranks an `<optional>` element inside it.
        let derivation = if dep.profile.is_some() { "maven-profile" } else { "maven-optional-element" };
        extra_annotations.insert(
            "waybill:optional-derivation".to_string(),
            serde_json::Value::String(derivation.to_string()),
        );
    }
    // Milestone 236 (C151): universalize `waybill:unresolved-reason`
    // on design-tier components. The maven reader's design-tier path
    // fires when a `<dependency>` has an empty `<version>` or an
    // unresolved `${property}` placeholder — see the tier decision
    // above at `resolve_maven_property`.
    if tier == waybill_common::types::vocab::SbomTier::Design {
        // Spec 1982 (FR-003): a versionless declaration whose parent chain
        // stopped at a POM the scan could not find says where it stopped.
        let missing = effective
            .and_then(|e| e.missing_parent.as_ref())
            .filter(|_| dep.version.as_deref().is_none_or(str::is_empty));
        // Spec 1986 (#2116): an absent imported BOM, when no parent stopped
        // the chain first.
        let missing_boms = effective
            .map(|e| e.missing_boms.as_slice())
            .filter(|b| !b.is_empty() && dep.version.as_deref().is_none_or(str::is_empty));
        let reason = match (missing, missing_boms) {
            _ if is_range => "version range in pom.xml; no version resolved".to_string(),
            (Some(parent), _) => missing_parent_reason(
                parent,
                cache.is_some_and(|c| c.host_requested),
                effective.map(|e| e.missing_parent_lookup).unwrap_or_default(),
            ),
            (None, Some(boms)) => missing_bom_reason(boms, cache.is_some_and(|c| c.host_requested)),
            (None, None) => "no <version> in pom.xml; no dependency-reduced-pom.xml or effective-pom fallback".to_string(),
        };
        extra_annotations.insert("waybill:unresolved-reason".to_string(), serde_json::Value::String(reason));
    }
    // Spec 1985 (R6, C345): a managed version or scope from outside the tree.
    if let Some(eff) = effective {
        let key = (group_id.clone(), artifact_id.clone());
        let own_scope = dep.scope.as_deref().map(str::trim).is_some_and(|s| !s.is_empty());
        let version_source = version_from_management.then(|| eff.version_sources.get(&key)).flatten();
        let scope_source =
            (!own_scope && eff.managed_scopes.contains_key(&key)).then(|| eff.scope_sources.get(&key)).flatten();
        add_management_records(&mut extra_annotations, management_record(version_source, scope_source));
    }
    // Spec 1986 (#2117): hashes the host's repository supplied are the host's.
    add_management_records(&mut extra_annotations, artifact_hashes.as_ref().and_then(ArtifactHashes::host_record));

    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: artifact_id,
        version: resolved_version,
        arch: None,
        source_path: source_path.to_string(),
        depends: Vec::new(),
        maintainer: None,
        licenses: Vec::new(),
        // Milestone 052/part-2: native lifecycle-scope mapping per
        // FR-007. `<scope>test</scope>` → Test (SPDX 2.3
        // TEST_DEPENDENCY_OF; SPDX 3 lifecycleScope:test);
        // `<scope>provided</scope>` → Build (compile-time only, not
        // bundled at runtime — SPDX 2.3 BUILD_DEPENDENCY_OF;
        // SPDX 3 lifecycleScope:build); `compile`, `runtime`,
        // `system`, `import`, or absent → Runtime.
        //
        // Milestone 184 US1: overlay `<optional>true</optional>` per
        // the data-model.md §3 US1 decision matrix — the m184 optional
        // classification only fires when the base scope is default-
        // Runtime OR unrecognized. Test/Build classifications win over
        // Optional per Decision 2 (scope-wins-over-optional).
        lifecycle_scope,
        requirement_ranges,
        // Mark as workspace to distinguish from BFS-inferred transitive
        // coords (source_type = "transitive"). `app` (the scanned
        // project itself) also gets this tag.
        source_type: Some("workspace".to_string()),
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
        sbom_tier: Some(tier),
        shade_relocation: None,
        extra_annotations,
        binary_role: None,
    })
}

/// Spec 1985 (R1): whether a dependency's own dependency is in its consumer's
/// graph, by Maven's scope table: at `compile` or `runtime` scope (or none),
/// and not `<optional>`. `test`, `provided` and `system` are not transitive.
/// `eff` is the declaring POM's, for a scope its own management sets.
fn is_transitive(dep: &PomDependency, eff: Option<&EffectivePom>) -> bool {
    !dep.optional && matches!(effective_scope(dep, eff), None | Some("" | "compile" | "runtime"))
}

/// BFS the M2 repo cache starting from `seeds` and emit one
/// `PackageDbEntry` per unique coord reached. Cycle-safe via a
/// `seen` set keyed on `"group:artifact:version"`; cache-miss
/// branches terminate with `depends: vec![]` and stop exploring.
///
/// The seeds are expected to be already-resolved concrete coords —
/// callers filter out deps with placeholder groups / versions before
/// handing them to this function, because no cache lookup is
/// possible without a full `(group, artifact, version)` triple.
///
/// Returned entries carry `sbom_tier = "source"` and
/// `source_type = "transitive"` to distinguish them from the
/// project-declared direct deps (`source_type = "workspace"`).
/// Per-node property resolution uses the upstream pom's own
/// `<properties>` + `${project.*}` derived from the current coord —
/// NOT the scanned root's properties.
/// `on_disk_jar_coords`: artifact-presence gate (M1 + M6
/// version-aware tightening). When `Some`, a BFS cache-hit emission
/// fires only when the coord's full
/// `(group, artifact, version)` tuple appears in this set — i.e.
/// the JAR walk found a corresponding JAR with that exact version
/// in the scanned rootfs. When `None`, the gate is off
/// (backward-compat for unit tests that exercise BFS behavior in
/// isolation without a JAR-walk context). POMs whose coords are in
/// the rootfs `.m2` cache but have no JAR on disk (parent POMs,
/// BOM aggregators with `<packaging>pom</packaging>`) still drive
/// BFS traversal for resolution but don't surface as components.
///
/// **M6 rationale for version-aware key:** the original M1 used a
/// `(group, artifact)` key in the theory that "the coord family
/// being present is enough — different versions suggest BFS is
/// fabricating edges." That was backwards: the coarser key is more
/// PERMISSIVE (any version of the coord passes). Real-world
/// failure: `/usr/share/java/maven-artifact-3.9.6.jar` on disk, but
/// BFS resolves `maven-artifact@3.2.5` through a cached parent POM
/// — pre-M6, 3.2.5 emitted as a FP. Post-M6 the gate checks for
/// the exact `3.2.5` and correctly drops.
#[cfg(test)]
fn bfs_transitive_poms(
    cache: &MavenRepoCache,
    store: &PomStore,
    seeds: &[(String, String, String)],
    project_management: Option<&EffectivePom>,
    include_declared_deps: bool,
    source_path: &str,
    on_disk_jar_coords: Option<&HashSet<(String, String, String)>>,
) -> Vec<PackageDbEntry> {
    bfs_transitive_poms_walked(cache, store, seeds, project_management, include_declared_deps, source_path, on_disk_jar_coords).0
}

/// Spec 1987 (research R4): where a POM the walk read came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PomFrom {
    /// The scanned tree: a repository inside it, or a JAR's embedded POM.
    Tree,
    /// The host's repository (`--maven-host-repository`), by the POM's path
    /// relative to the repository root.
    Host { pom: String },
}

/// Spec 1987 (research R4): a coordinate whose POM the walk read, whether or
/// not the walk emitted it.
#[derive(Clone, Debug)]
pub struct Walked {
    /// Its POM's dependencies, by package URL at the walked version.
    pub edges: Vec<String>,
    pub from: PomFrom,
}

impl Walked {
    /// The C345 element of a list a host POM gave.
    fn host_record(&self) -> Option<ManagementRecord> {
        match &self.from {
            PomFrom::Host { pom } => Some(("host-repository".to_string(), pom.clone(), "dependencies")),
            PomFrom::Tree => None,
        }
    }
}

/// [`bfs_transitive_poms`], also returning every POM the walk read, by
/// package URL (spec 1987, research R4): a declared dependency takes its
/// edges from it whatever the walk decided to emit.
fn bfs_transitive_poms_walked(
    cache: &MavenRepoCache,
    store: &PomStore,
    seeds: &[(String, String, String)],
    project_management: Option<&EffectivePom>,
    include_declared_deps: bool,
    source_path: &str,
    on_disk_jar_coords: Option<&HashSet<(String, String, String)>>,
) -> (Vec<PackageDbEntry>, HashMap<String, Walked>) {
    use std::collections::VecDeque;

    let mut walked: HashMap<String, Walked> = HashMap::new();
    let mut out: Vec<PackageDbEntry> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<(String, String, String)> = VecDeque::new();
    // Memoize effective-POM computation across the entire BFS so a
    // heavily-referenced parent POM (e.g. `org.sonatype.oss:oss-parent`)
    // is parsed + merged exactly once per scan.
    let mut memo: EffectivePomMemo = HashMap::new();
    for coord in seeds {
        queue.push_back(coord.clone());
    }
    // Spec 1985 (R2, #2099): the project's own management reaches its
    // transitive dependencies, version and scope, as Maven's dependency
    // management "takes precedence over dependency mediation".
    let managed_version = |g: &str, a: &str| -> Option<String> {
        project_management?.dependency_management.get(&(g.to_string(), a.to_string())).cloned()
    };
    let managed_scope = |g: &str, a: &str| -> Option<waybill_common::resolution::LifecycleScope> {
        let scope = project_management?.managed_scopes.get(&(g.to_string(), a.to_string()))?;
        lifecycle_scope_from_maven(Some(scope.as_str()))
    };
    // Spec 1985 (R6, C345): where those managed values came from.
    let managed_record = |g: &str, a: &str| -> Vec<ManagementRecord> {
        let Some(pm) = project_management else { return Vec::new() };
        let key = (g.to_string(), a.to_string());
        let version = pm.dependency_management.contains_key(&key).then(|| pm.version_sources.get(&key)).flatten();
        let scope = pm.managed_scopes.contains_key(&key).then(|| pm.scope_sources.get(&key)).flatten();
        management_record(version, scope)
    };

    while let Some((group, artifact, version)) = queue.pop_front() {
        let key = coord_key(&group, &artifact, &version);
        if !seen.insert(key) {
            continue;
        }

        let Some((bytes, source)) = fetch_pom_bytes(store, cache, &group, &artifact, &version)
        else {
            // Cache miss — no .pom and no .jar on disk for this coord,
            // either in the scanned rootfs or the host cache.
            // In artifact scope (default for image scans) this is a
            // declared-but-not-on-disk transitive and is dropped. In
            // manifest scope (path scans, or `--include-declared-deps`)
            // we still emit it with no outbound edges — matches the
            // pre-dual-SBOM behavior and gives source-tree users a
            // "what would be pulled in" view.
            //
            // See docs/reference/sbom-scopes.md,. TODO(sbom-kind): drive this from the kind flag.
            if include_declared_deps {
                if let Some(mut entry) = build_transitive_entry(
                    &group,
                    &artifact,
                    &version,
                    Vec::new(),
                    source_path,
                    Some(cache),
                ) {
                    if let Some(scope) = managed_scope(&group, &artifact) {
                        entry.lifecycle_scope = Some(scope);
                    }
                    add_management_records(&mut entry.extra_annotations, managed_record(&group, &artifact));
                    // Spec 1986 (research R2): no POM, so no dependency list.
                    waybill_catalog::entry::DependenciesUnread::List.mark(&mut entry.extra_annotations);
                    out.push(entry);
                }
            }
            continue;
        };

        let upstream = parse_pom_xml(&bytes);
        // Build the effective POM: merges properties and
        // dependencyManagement up the full parent chain so deps
        // with no inline version or with `${...}` placeholders can
        // resolve through inherited declarations. Resolution
        // consumes parent/BOM bytes regardless of their source
        // (rootfs or host) — that fallback is required for
        // correctness when parent POMs aren't shipped in the image.
        let mut parent_seen: HashSet<String> = HashSet::new();
        let effective = build_effective_pom(upstream, cache, store, &mut parent_seen, &mut memo);

        // Collect this coord's declared outbound edges. Spec 1985 (R3): by
        // package URL, at the version this POM resolves, so the edge cannot
        // land on another version sharing the artifactId (the scan-wide name
        // index keys no version). `name_unemitted_depends` turns one nothing
        // emitted back into a name.
        let edges: Vec<String> = effective
            .doc
            .dependencies
            .iter()
            // Spec 1985 (R1): Maven's scope table.
            .filter(|d| is_transitive(d, Some(&effective)))
            // Spec 1982 (#2088): a non-default profile's dependency is not
            // this POM's, for its consumers.
            .filter(|d| d.profile.is_none())
            // Only emit an edge when the dep's version can be resolved
            // (either inline, via properties, or via dep-management).
            // This matches Maven's behavior: an unresolvable version
            // would fail the build, so we don't fabricate the edge.
            .filter_map(|d| {
                let g = resolve_dep_group(d, &effective)?;
                let a = resolve_dep_artifact(d, &effective)?;
                let v = managed_version(&g, &a)
                    .or_else(|| resolve_dep_version(d, &effective))
                    .filter(|v| !v.is_empty())?;
                build_maven_purl(&g, &a, &v).map(|p| p.as_str().to_string())
            })
            .collect();

        // Emit a component for this coord ONLY when the POM bytes
        // came from the scanned rootfs. Host-sourced POMs represent
        // the operator's laptop cache — their bytes aren't in the
        // scanned image, so the coord isn't an artifact in scope.
        // BFS continues regardless so transitive edges still resolve
        // through host-cached parent chains (correctness preserved).
        //
        // This is the decisive gate that stops host-cache coords
        // from leaking into scanned-image SBOMs (the 141 Maven FPs
        // on polyglot-builder-image were all host-resolved).
        // Artifact-presence gate (M1): even when the POM bytes are
        // from the rootfs, require a matching JAR on disk before
        // emitting. Rootfs `.m2/repository/` caches routinely
        // contain parent POMs and BOM aggregators
        // (`<packaging>pom</packaging>`) that have no distributable
        // JAR — those POMs legitimately drive resolution but
        // shouldn't surface as components.
        //
        // Two-source check:
        //   1. `on_disk_jar_coords` — JARs the scanner's
        //      `walk_jar_maven_meta` found outside `.m2/` (e.g.
        //      `/app/*.jar`, `/usr/share/java/*.jar`). Keyed on
        //      `(group, artifact, version)` — version-aware as of
        //      M6 so a disk JAR at `maven-artifact-3.9.6.jar`
        //      doesn't green-light a BFS-resolved
        //      `maven-artifact@3.2.5` reference through some
        //      unrelated parent POM chain.
        //   2. `cache.has_rootfs_jar(g, a, v)` — JARs living INSIDE
        //      `.m2/repository/<path>/<artifact>-<version>.jar`.
        //      The artifact walker skips `.m2/` (hidden dir), so
        //      this filesystem check catches cache-resident JARs.
        //      Already version-specific.
        //
        // When `on_disk_jar_coords` is `None` (tests that exercise
        // BFS in isolation without a JAR-walk context), gate is
        // off and Phase 1's `PomSource::Rootfs` check alone
        // decides emission.
        let jar_on_disk = match on_disk_jar_coords {
            Some(set) => {
                set.contains(&(group.clone(), artifact.clone(), version.clone()))
                    || cache.has_rootfs_jar(&group, &artifact, &version)
            }
            None => true,
        };
        // Spec 1987 (research R4): every POM read is indexed, emitted or not.
        let walk = Walked {
            edges: edges.clone(),
            from: match source {
                PomSource::Rootfs => PomFrom::Tree,
                PomSource::Host => PomFrom::Host { pom: repository_pom_path(&group, &artifact, &version) },
            },
        };
        if let Some(purl) = build_maven_purl(&group, &artifact, &version) {
            walked.insert(purl.as_str().to_string(), walk.clone());
        }
        // Spec 1987 (#2121, research R5): a host POM is read only with
        // `--maven-host-repository`; in manifest scope the coordinate it
        // describes is emitted, recorded as the host's. In artifact scope it
        // is not, as a coordinate with no bytes in the image is not.
        let host_emit = matches!(source, PomSource::Host) && include_declared_deps;
        if (matches!(source, PomSource::Rootfs) && jar_on_disk) || host_emit {
            if let Some(mut entry) = build_transitive_entry(
                &group,
                &artifact,
                &version,
                edges,
                source_path,
                Some(cache),
            ) {
                if let Some(scope) = managed_scope(&group, &artifact) {
                    entry.lifecycle_scope = Some(scope);
                }
                add_management_records(&mut entry.extra_annotations, managed_record(&group, &artifact));
                add_management_records(&mut entry.extra_annotations, walk.host_record());
                out.push(entry);
            }
        } else {
            tracing::trace!(
                target: "waybill::scan_fs::package_db::maven",
                group = %group,
                artifact = %artifact,
                version = %version,
                "BFS resolved coord via host cache; consulted for resolution but not emitted",
            );
        }

        // Enqueue each resolvable upstream dep's concrete coord for
        // BFS continuation. Uses effective-POM resolution so
        // version-less deps (guava-parent's `<dependencyManagement>`
        // pattern) and `${...}` placeholders (jackson's
        // `${jackson.version.core}`) both resolve to concrete coords.
        for dep in &effective.doc.dependencies {
            if !is_transitive(dep, Some(&effective)) {
                continue;
            }
            // Spec 1982 (#2088): not walked into a non-default profile.
            if dep.profile.is_some() {
                continue;
            }
            let Some(g) = resolve_dep_group(dep, &effective) else {
                continue;
            };
            let Some(a) = resolve_dep_artifact(dep, &effective) else {
                continue;
            };
            let Some(v) = managed_version(&g, &a).or_else(|| resolve_dep_version(dep, &effective)) else {
                continue;
            };
            if v.is_empty() {
                continue;
            }
            queue.push_back((g, a, v));
        }
    }

    (out, walked)
}

/// Build a `PackageDbEntry` for a BFS-discovered coord. `depends`
/// holds the outbound edges (artifactIds). `source_type = "transitive"`
/// marks this as cache-inferred rather than scanned-project-declared.
///
/// Probes the M2 cache for a sidecar SHA hash for this coord
/// (`<a>-<v>.jar.sha512` etc.) and attaches whichever is strongest.
/// `cache` may be `None` for synthetic / non-cache callers (tests).
fn build_transitive_entry(
    group: &str,
    artifact: &str,
    version: &str,
    depends: Vec<String>,
    source_path: &str,
    cache: Option<&MavenRepoCache>,
) -> Option<PackageDbEntry> {
    let purl = build_maven_purl(group, artifact, version)?;
    let artifact_hashes = cache.map(|c| c.read_artifact_hashes(group, artifact, version));
    let hashes = artifact_hashes.as_ref().map(|h| h.hashes.clone()).unwrap_or_default();
    // Spec 1986 (#2117): hashes the host's repository supplied are the host's.
    let mut extra_annotations = std::collections::BTreeMap::new();
    add_management_records(&mut extra_annotations, artifact_hashes.as_ref().and_then(ArtifactHashes::host_record));
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: artifact.to_string(),
        version: version.to_string(),
        arch: None,
        source_path: source_path.to_string(),
        depends,
        maintainer: None,
        licenses: Vec::new(),
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: Some("transitive".to_string()),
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
    })
}

#[allow(clippy::too_many_arguments)]
fn jar_pom_to_entry(
    p: &PomProperties,
    depends: Vec<String>,
    source_path: &str,
    sidecar_hash: Option<waybill_common::types::hash::ContentHash>,
    archive_sha256: Option<waybill_common::types::hash::ContentHash>,
    parent_purl: Option<String>,
    co_owned_by: Option<String>,
    // Milestone 130 US2: walker-prepared annotations for nested-JAR
    // entries. Empty for top-level entries (alpha.48 byte-identical
    // emission path preserved).
    walker_annotations: std::collections::BTreeMap<String, serde_json::Value>,
) -> Option<PackageDbEntry> {
    let purl = build_maven_purl(&p.group_id, &p.artifact_id, &p.version)?;
    let mut hashes: Vec<waybill_common::types::hash::ContentHash> = Vec::new();
    hashes.extend(sidecar_hash);
    // `archive_sha256` is the SHA-256 of the JAR file on disk. When
    // the JAR is co-owned by an OS package-db reader (RPM/deb/apk),
    // the archive hash is more naturally attached to the OS
    // component (which "owns" the bytes); the Maven coord's identity
    // is the embedded pom.properties, not the archive. Dropping the
    // hash here keeps dedup cleaner — the OS reader's file-occurrence
    // hash remains authoritative.
    if co_owned_by.is_none() {
        hashes.extend(archive_sha256);
    }
    // Milestone 131 US2b: consume the `waybill:nested-licenses`
    // plumbing annotation (a JSON array of raw `<license>/<name>`
    // strings from the nested JAR's pom.xml) and canonicalize each
    // via `SpdxExpression::try_canonical`. Strip the plumbing
    // annotation from the output map (it's not a wire-format primary
    // — the canonical `licenses[]` field is). Add
    // `waybill:license-source = "pom-xml"` when at least one license
    // was successfully canonicalized.
    let mut walker_annotations = walker_annotations;
    let nested_licenses_raw = walker_annotations
        .remove("waybill:nested-licenses")
        .and_then(|v| match v {
            serde_json::Value::Array(a) => Some(a),
            _ => None,
        })
        .unwrap_or_default();
    let mut licenses: Vec<waybill_common::types::license::SpdxExpression> = Vec::new();
    for entry in nested_licenses_raw {
        let Some(raw) = entry.as_str() else { continue };
        match waybill_common::types::license::SpdxExpression::try_canonical(raw) {
            Ok(expr) => licenses.push(expr),
            Err(_) => {
                tracing::debug!(
                    target: "waybill::scan_fs::package_db::maven",
                    raw_name = %raw,
                    "nested-JAR <license><name> not canonical SPDX; skipping"
                );
            }
        }
    }
    if !licenses.is_empty() {
        walker_annotations.insert(
            "waybill:license-source".to_string(),
            serde_json::Value::String("pom-xml".to_string()),
        );
    }
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: p.artifact_id.clone(),
        version: p.version.clone(),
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
        detected_go: None,
        confidence: None,
        binary_packed: None,
        raw_version: None,
        parent_purl,
        npm_role: None,
        co_owned_by,
        hashes,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
        shade_relocation: None,
        extra_annotations: walker_annotations,
        binary_role: None,
    })
}

// ---------------------------------------------------------------------------
// Reader
// ---------------------------------------------------------------------------

/// Backward-compat shim for tests. Delegates to [`read_with_claims`]
/// with empty claim sets. Production code goes through
/// `read_with_claims` directly via the package-db walker's claim set
/// so RPM-owned Maven JARs are skipped (conformance bug 2b).
#[cfg(test)]
/// Legacy `pub fn read()` — retained during FR-004 coexistence.
#[allow(dead_code)]
pub fn read(
    rootfs: &Path,
    include_dev: bool,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> Vec<PackageDbEntry> {
    let claimed = std::collections::HashSet::new();
    #[cfg(unix)]
    let claimed_inodes = std::collections::HashSet::new();
    // Backward-compat shim. Defaults to include_declared_deps=true so
    // tests and other non-orchestrator callers get the pre-dual-SBOM
    // behavior (permissive — emit everything the POMs declare).
    // Production callers go through read_with_claims directly.
    // Discard the scan-target coord — backward-compat shim for
    // tests that only need the entries list.
    let (entries, _scan_target) = read_with_claims(
        rootfs,
        include_dev,
        true,
        &claimed,
        #[cfg(unix)]
        &claimed_inodes,
        None,
        exclude_set,
    );
    entries
}

/// Read Maven coords from the rootfs.
///
/// `include_declared_deps` gates emission of declared-but-not-on-disk
/// coords (see docs/reference/sbom-scopes.md,). When **false** (strict artifact scope, default for image
/// scans): the pom.xml-declared direct-dep loop skips coords whose
/// JAR isn't in the JAR-walk coord_index AND whose .pom isn't in the
/// `.m2/repository/` cache; the BFS cache-miss branch in
/// `bfs_transitive_poms` also skips. When **true** (manifest scope,
/// default for path / source-tree scans): every declared coord is
/// emitted regardless of on-disk presence, matching the pre-flag
/// behavior — source-tree users get an SBOM of what WOULD be pulled
/// in on install/build.
///
/// TODO(sbom-kind): when `--sbom-kind {artifact, manifest}` lands as
/// a first-class CLI flag, this parameter becomes the kind selector
/// rather than a raw bool. Default auto-detection stays the same
/// (image → artifact, path → manifest).
#[allow(dead_code, clippy::too_many_arguments)] // T039: legacy shim kept for backward compat; no longer called from read_all.
pub fn read_with_claims(
    rootfs: &Path,
    include_dev: bool,
    include_declared_deps: bool,
    claimed: &std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &std::collections::HashSet<(u64, u64)>,
    scan_target_name: Option<&str>,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> (Vec<PackageDbEntry>, Option<ScanTargetCoord>) {
    // Legacy shim: discover paths via the safe_walk-based walkers, then
    // delegate to finalize().
    let (pom_files, jar_files) = find_maven_artifacts(rootfs, exclude_set);
    let paths = MavenDiscoveredPaths {
        pom_files,
        jar_files,
    };
    finalize(
        paths,
        rootfs,
        include_dev,
        include_declared_deps,
        claimed,
        #[cfg(unix)]
        claimed_inodes,
        scan_target_name,
        waybill_catalog::options::ScanMode::Path,
        exclude_set,
    )
}

/// [`finalize_with_unread`] without the unread records, for callers that
/// need only the entries.
#[allow(clippy::too_many_arguments)]
pub fn finalize(
    paths: MavenDiscoveredPaths,
    rootfs: &Path,
    include_dev: bool,
    include_declared_deps: bool,
    claimed: &std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &std::collections::HashSet<(u64, u64)>,
    scan_target_name: Option<&str>,
    scan_mode: waybill_catalog::options::ScanMode,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> (Vec<PackageDbEntry>, Option<ScanTargetCoord>) {
    let (out, coord, _unread) = finalize_with_unread(
        paths,
        rootfs,
        include_dev,
        include_declared_deps,
        claimed,
        #[cfg(unix)]
        claimed_inodes,
        scan_target_name,
        scan_mode,
        exclude_set,
    );
    (out, coord)
}

/// Post-walker entry — takes precomputed pom + jar paths. Called from
/// `read_with_claims` (legacy path) and from `run_shared_walker_pilot`
/// (shared-walker path).
#[allow(clippy::too_many_arguments)] // Legacy signature inherited from read_with_claims.
pub fn finalize_with_unread(
    paths: MavenDiscoveredPaths,
    rootfs: &Path,
    include_dev: bool,
    include_declared_deps: bool,
    claimed: &std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &std::collections::HashSet<(u64, u64)>,
    scan_target_name: Option<&str>,
    // Spec 1972: an image scan takes no JAR as its subject.
    scan_mode: waybill_catalog::options::ScanMode,
    // T039 (2026-08-23): `exclude_set` is no longer used inside
    // finalize — main-module pom filtering now derives from the
    // pilot-collected `pom_files` ancestor-path filter instead of
    // calling `find_top_level_poms(rootfs, exclude_set)`. Kept in
    // the signature for callers passing it (backward compat).
    _exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> (Vec<PackageDbEntry>, Option<ScanTargetCoord>, Vec<waybill_catalog::identity_records::UnnamedDeclaration>) {
    let mut out: Vec<PackageDbEntry> = Vec::new();
    // Spec 1981 (FR-014): declared dependencies whose coordinate kept a
    // `${…}` placeholder, for C341 and the `declarations-unread` count.
    let mut unread: Vec<waybill_catalog::identity_records::UnnamedDeclaration> = Vec::new();
    let mut seen_purls: HashSet<String> = HashSet::new();
    // Spec 1987 (research R6): every coordinate whose POM a walk read.
    let mut walked_lists: HashSet<String> = HashSet::new();
    // Populated when the JAR walker identifies a scan-subject
    // primary coord (target-name match or fat-jar heuristic). The
    // caller promotes this to `metadata.component` instead of the
    // generic placeholder.
    let mut scan_target_coord: Option<ScanTargetCoord> = None;
    // Defensive sort — shared walker + legacy safe_walk both sort but
    // via different code paths.
    let MavenDiscoveredPaths {
        mut pom_files,
        mut jar_files,
    } = paths;
    pom_files.sort();
    jar_files.sort();
    // Discover M2 repo cache once per scan. Each dep's own pom.xml
    // sits at <repo>/<group-as-path>/<artifact>/<version>/<artifact>-<version>.pom;
    // fetching it gives us that dep's own <dependencies> block for
    // transitive edges.
    let repo_cache = MavenRepoCache::discover(rootfs);
    if repo_cache.total_roots() > 0 {
        tracing::debug!(
            target: "waybill::scan_fs::package_db::maven",
            rootfs = %rootfs.display(),
            repo_roots = repo_cache.total_roots(),
            "Maven repo cache discovered",
        );
    }
    // Unified POM bytestore: populated incrementally as we scan JARs
    // and fetch POMs. Parent-chain lookups check this first (covers
    // JAR-embedded parents) and fall back to the M2 cache on disk.
    let mut pom_store: PomStore = HashMap::new();

    // Walk JARs up front so their embedded pom.xml bytes land in
    // `pom_store` before BFS runs. This lets parent-chain resolution
    // find parents shipped in-JAR (e.g. uber-JARs that vendor their
    // full parent hierarchy).
    //
    // v7 (dual-identity): walk every JAR for embedded Maven meta,
    // including those whose on-disk path is already claimed by a
    // package-db reader (dpkg / apk / rpm). Fedora's `dnf install
    // maven` drops JARs at `/usr/share/java/*.jar` — the RPM owns
    // the bytes, but the JAR's `META-INF/maven/.../pom.properties`
    // carries a semantically distinct Maven identity
    // (ecosystem-independent GAV vs. distro-specific NEVRA) that
    // downstream tools legitimately need.
    //
    // Claimed JARs get a third field in `jar_meta`: the ecosystem
    // ("rpm" / "deb" / "apk") that co-owns the bytes. This
    // eventually flows into `PackageDbEntry.co_owned_by` so the CDX
    // emitter can tag the component with `waybill:co-owned-by` for
    // provenance.
    //
    // The original conformance-bug-2b concern about empty versions
    // from unresolved `${project.version}` placeholders is already
    // handled upstream in `parse_pom_properties` — placeholder
    // versions return `None` and never surface as components.
    // Feature 007 US1: Fedora `/usr/share/maven-poms/` sidecar POM
    // reader. Built once per scan; lookups are O(1). On rootfs that
    // isn't Fedora-shaped the index is empty and the sidecar path is
    // a full no-op.
    let sidecar_index = crate::maven_sidecar::FedoraSidecarIndex::build(rootfs);
    // Milestone 042 US2: Debian `/usr/share/maven-repo/` GAV-tree
    // sidecar reader. Built once per scan; same shape as the
    // Fedora index. Empty on non-Debian rootfs.
    let debian_sidecar = crate::maven_sidecar::DebianSidecarIndex::build(rootfs);
    let mut sidecar_resolved: usize = 0;
    let mut jar_meta: Vec<(String, Vec<EmbeddedMavenMeta>, Option<String>)> = Vec::new();
    // Feature 009: shade-relocation ancestors parsed from each JAR's
    // `META-INF/DEPENDENCIES` file, keyed by the JAR's source path.
    // Populated during the JAR loop; consumed in the emission loop
    // below (keyed off the same `source_path`).
    let mut shade_ancestors_by_jar: HashMap<String, Vec<ShadeAncestor>> = HashMap::new();
    for jar_path in &jar_files {
        let co_owned_by = if waybill_catalog::catalog::is_path_claimed(
            jar_path,
            claimed,
            #[cfg(unix)]
            claimed_inodes,
        ) {
            // Which ecosystem claimed it? We don't currently surface
            // the owner identity from the claim set (it's a flat
            // `HashSet<PathBuf>`), so we pick a heuristic from the
            // on-disk path: paths under `/usr/share/java/` are
            // almost always RPM-owned on Fedora-family images;
            // anything else we tag generically. A future refinement
            // would wire owner identity through the claim machinery
            // (would need `HashMap<PathBuf, String>` from each
            // package-db reader).
            let path_str = jar_path.to_string_lossy();
            let ecosystem = if path_str.contains("/usr/share/java/")
                || path_str.contains("/usr/lib/java/")
            {
                "rpm"
            } else {
                "package-db"
            };
            tracing::debug!(
                target: "waybill::scan_fs::package_db::maven",
                path = %jar_path.display(),
                co_owned_by = ecosystem,
                "walking claimed JAR for embedded Maven meta (dual-identity)"
            );
            Some(ecosystem.to_string())
        } else {
            None
        };
        // Feature 009: parse `META-INF/DEPENDENCIES` (Apache Maven
        // Dependency Plugin output) for shade-relocated ancestor
        // coords. Stash per-JAR; emitted later once the primary coord
        // is known. Absent DEPENDENCIES file → no-op. FR-002b's
        // bytecode-presence filter needs the primary group_id and
        // runs at emission time (see the `shade_ancestors_by_jar`
        // drain below), not here.
        if let Some(deps_bytes) = read_jar_entry_bytes(jar_path, "META-INF/DEPENDENCIES") {
            let ancestors = parse_dependencies_file(&deps_bytes);
            if !ancestors.is_empty() {
                shade_ancestors_by_jar
                    .insert(jar_path.to_string_lossy().into_owned(), ancestors);
            }
        }
        let meta = walk_jar_maven_meta(jar_path);
        if meta.is_empty() {
            // Feature 007 US1: Fedora sidecar POM fallback. When the
            // JAR has no embedded `META-INF/maven/` (Fedora's xmvn
            // strips it during RPM build), try the sidecar index at
            // `/usr/share/maven-poms/`. On miss, the JAR falls
            // through to generic-binary emission per FR-005.
            // Try the Fedora sidecar first (FR-005 winner-on-collision
            // rule). Falls through to the Debian sidecar on miss.
            // Milestone 042 US2: the Debian path covers Debian /
            // Ubuntu Java images where `apt-get install lib*-java` has
            // populated `/usr/share/maven-repo/` with GAV-tree POMs.
            let resolved: Option<(&Path, (String, String, String))> = if let Some(p) =
                sidecar_index.lookup_for_jar(jar_path)
            {
                crate::maven_sidecar::resolve_coords(p, &sidecar_index).map(|gav| (p, gav))
            } else if let Some(p) = debian_sidecar.lookup_for_jar(jar_path) {
                crate::maven_sidecar::resolve_coords(p, &debian_sidecar).map(|gav| (p, gav))
            } else {
                None
            };
            if let Some((sidecar_pom_path, (g, a, v))) = resolved {
                tracing::debug!(
                    target: "waybill::scan_fs::package_db::maven",
                    jar = %jar_path.display(),
                    sidecar_pom = %sidecar_pom_path.display(),
                    group = %g,
                    artifact = %a,
                    version = %v,
                    "maven sidecar resolved"
                );
                let synthetic = EmbeddedMavenMeta {
                    coord: PomProperties {
                        group_id: g,
                        artifact_id: a,
                        version: v,
                    },
                    declared_deps: Vec::new(),
                    pom_xml_bytes: None,
                    sidecar_hash: None,
                    archive_sha256: None,
                    is_primary: true,
                    extra_annotations: Default::default(),
                };
                jar_meta.push((
                    jar_path.to_string_lossy().into_owned(),
                    vec![synthetic],
                    co_owned_by,
                ));
                sidecar_resolved += 1;
            }
            continue;
        }
        for m in &meta {
            if let Some(ref bytes) = m.pom_xml_bytes {
                let key = coord_key(&m.coord.group_id, &m.coord.artifact_id, &m.coord.version);
                pom_store.entry(key).or_insert_with(|| bytes.clone());
            }
        }
        jar_meta.push((jar_path.to_string_lossy().into_owned(), meta, co_owned_by));
    }
    if sidecar_resolved > 0 {
        tracing::info!(
            target: "waybill::scan_fs::package_db::maven",
            rootfs = %rootfs.display(),
            resolved = sidecar_resolved,
            fedora_indexed = sidecar_index.len(),
            debian_indexed = debian_sidecar.len(),
            "maven sidecar scan: resolved N JARs via /usr/share/maven-poms/ + /usr/share/maven-repo/"
        );
    }

    // On-disk coord index: `(group, artifact)` is "on disk" when either a
    // JAR with that coord was found or an `<artifact>-<version>.pom` sits
    // in the `.m2/repository/` cache. This index drives the
    // `include_declared_deps = false` gate below — a pom.xml-declared dep
    // is emitted only when its coord has actual bytes backing it.
    //
    // Cache-HIT .pom counts as "on disk" even without a .jar: the POM
    // itself is a real artifact and the dep's transitive edges can still
    // be resolved through it.
    //
    // See docs/reference/sbom-scopes.md for
    // the principle; this is the enforcement point for Maven.
    let mut on_disk_coords: HashSet<(String, String)> = HashSet::new();
    for (_src, meta_list, _co_owned) in &jar_meta {
        for m in meta_list {
            on_disk_coords.insert((m.coord.group_id.clone(), m.coord.artifact_id.clone()));
        }
    }
    // Stricter JAR-only set (M1 + M6 version-aware). Drives the
    // BFS transitive-emission gate: a coord only emits as
    // `source_type="transitive"` when a matching JAR was found in
    // the scanned rootfs AT THE EXACT VERSION. POM-only coords
    // (parent POMs, BOM aggregators with `<packaging>pom</packaging>`)
    // legitimately drive BFS traversal for resolution but aren't
    // distributable artifacts — they shouldn't surface as components.
    // Version-aware so a disk JAR at `maven-artifact-3.9.6.jar`
    // doesn't accidentally green-light BFS emission of
    // `maven-artifact@3.2.5` (same coord family, wrong version).
    //
    // Built from `jar_meta` alone, before cached_pom_coords pulls
    // in POM-only entries.
    let mut on_disk_jar_coords: HashSet<(String, String, String)> = HashSet::new();
    for (_src, meta_list, _co_owned) in &jar_meta {
        for m in meta_list {
            on_disk_jar_coords.insert((
                m.coord.group_id.clone(),
                m.coord.artifact_id.clone(),
                m.coord.version.clone(),
            ));
        }
    }
    // Same cap as the unconditional `.m2` walk below; populating the
    // coord set is cheap enough that we don't need a separate budget.
    const MAVEN_CACHE_POM_LIMIT: usize = 10_000;
    let cached_pom_coords = repo_cache.walk_rootfs_poms(MAVEN_CACHE_POM_LIMIT);
    for (group, artifact, _version) in &cached_pom_coords {
        on_disk_coords.insert((group.clone(), artifact.clone()));
    }

    // Issue #856 — register the workspace's own POMs in `pom_store`
    // before any effective POM is built.
    //
    // `build_effective_pom` walks a POM's `<parent>` chain to inherit
    // `<properties>` and `<dependencyManagement>`, and resolves each
    // parent through `pom_store` first, then the M2 cache on disk. Until
    // now the store was fed only by JAR-embedded POMs and cache lookups,
    // so in a multi-module source checkout a child module could not find
    // its own reactor root — the parent is a sibling file in the tree
    // being scanned, present on disk and invisible to the lookup.
    //
    // The effect was that any dependency whose version comes from the
    // root's `<dependencyManagement>` resolved to `unknown`, while
    // siblings with an inline version resolved fine. On the `maven-guice`
    // corpus target that is `aopalliance` from `core/pom.xml` emitting
    // `@unknown` while `bnd` from the same file resolves.
    //
    // Each POM is stored under its effective coordinates (spec 1982, #2087):
    // a module that inherits its `<groupId>` from `<parent>` is a parent too,
    // and its children's chains stopped at it when only POMs declaring their
    // own group were stored. The first POM stored under a coordinate wins.
    for pom_path in &pom_files {
        let Ok(bytes) = std::fs::read(pom_path) else {
            continue;
        };
        if let Some(key) = in_tree_store_key(&parse_pom_xml(&bytes)) {
            pom_store.entry(key).or_insert_with(|| bytes.clone());
        }
    }

    // Spec 1985 (R3): each pom.xml's declared entries' package URLs, which its
    // main module names as its `depends` (as spec 1983's Gradle projects do).
    let mut declared_purls: HashMap<PathBuf, Vec<String>> = HashMap::new();
    for pom_path in &pom_files {
        let Ok(bytes) = std::fs::read(pom_path) else {
            continue;
        };
        let doc = parse_pom_xml(&bytes);
        let source_path = pom_path.to_string_lossy().into_owned();
        // Intentionally NOT emitting the project's own self_coord as a
        // component — it's the workspace root being scanned, not a
        // dependency consumed by it. This mirrors the cargo workspace
        // filter (`pkg.source.is_none()` skip at
        // `scan_fs/package_db/cargo.rs`) and the npm workspace-root
        // skip: only declared deps of the project surface as
        // components, never the project itself.
        //
        // Also note: the workspace-root coord is often unqualified
        // (e.g. `1.0-SNAPSHOT`), which conformance frameworks flag as
        // false-positive dependency claims — see bug report
        // `runs/waybill-2026-04-21-comparison.md` §1 for the polyglot
        // fixture case.
        // Build the project's own effective POM so direct deps with
        // no inline version or `${foo}`-placeholder versions (both
        // common when the project inherits from a parent/BOM) can
        // resolve through the parent chain.
        let mut project_seen: HashSet<String> = HashSet::new();
        let mut project_memo: EffectivePomMemo = HashMap::new();
        let project_eff = build_effective_pom(
            doc.clone(),
            &repo_cache,
            &pom_store,
            &mut project_seen,
            &mut project_memo,
        );

        // Direct deps from the scanned project's pom.xml. Each becomes a
        // component with source_type = "workspace"; its outbound edges
        // are populated from the BFS below (which ALSO walks the direct
        // deps' coords, so direct and transitive nodes share a
        // consistent edge shape).
        let mut direct_entries: Vec<(PomDependency, PackageDbEntry)> = Vec::new();
        let mut bfs_seeds: Vec<(String, String, String)> = Vec::new();
        for dep in &doc.dependencies {
            // Spec 1981 (FR-002, FR-014): a declared dependency whose group or
            // artifact keeps a `${…}` placeholder is recorded (C341) and
            // counted, never emitted with a placeholder purl or looked up.
            if include_declared_deps
                && (include_dev || !matches!(effective_scope(dep, Some(&project_eff)), Some("test")))
                && resolved_dep_coord(dep, &doc).is_none()
            {
                let declaration = format!("{}:{}", dep.group_id, dep.artifact_id);
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::maven",
                    file = %source_path,
                    declaration = %declaration,
                    "maven: dependency coordinate keeps a ${{...}} placeholder after expansion; not emitted"
                );
                unread.push(waybill_catalog::identity_records::UnnamedDeclaration {
                    file: waybill_catalog::root_path::portable_relative(
                        pom_path,
                        &rootfs.canonicalize().unwrap_or_else(|_| rootfs.to_path_buf()),
                    ),
                    declaration,
                    reason: waybill_catalog::identity_records::UnnamedReason::MavenPlaceholderUnresolved,
                });
                continue;
            }
            let Some(entry) =
                pom_dep_to_entry(dep, &doc, &source_path, include_dev, Some(&repo_cache), Some(&project_eff))
            else {
                continue;
            };
            declared_purls.entry(pom_path.clone()).or_default().push(entry.purl.as_str().to_string());
            // Resolve the dep's concrete (group, artifact, version)
            // through the effective POM. `group` drives both the BFS
            // seed and the on-disk gate below.
            let resolved_group = resolve_dep_group(dep, &project_eff);
            let resolved_version = resolve_dep_version(dep, &project_eff);
            // Spec 1981: the expanded artifactId (`entry` exists, so it does).
            let resolved_artifact = entry.name.clone();

            // Dual-SBOM gate: in artifact scope (image scan, default),
            // skip pom.xml-declared deps whose coord has no bytes on
            // disk. Manifest scope (path scan, or `--include-declared-deps`)
            // emits everything. See docs/reference/sbom-scopes.md,.
            //
            // TODO(sbom-kind): when `--sbom-kind {artifact,manifest}`
            // lands, drive this gate from the kind rather than a raw
            // bool flag.
            let on_disk = resolved_group
                .as_ref()
                .map(|g| on_disk_coords.contains(&(g.clone(), resolved_artifact.clone())))
                .unwrap_or(false);
            let emit = include_declared_deps || on_disk;

            // Seed BFS with the concrete (group, artifact, version) —
            // effective POM fills in values from parent depMgmt or
            // inherited properties. Drop the seed when either can't
            // be resolved (no concrete coord, no cache lookup possible).
            if let (Some(group), Some(version)) = (resolved_group, resolved_version) {
                // Spec 1984 (#2091): only an exact version is a coordinate
                // to walk (`[1.4.0]` walks `1.4.0`). A range seeds nothing:
                // unwalked, it was emitted as a source-tier `@[1.0,2.0)`.
                if let Some(version) = waybill_catalog::version_requirement::exact(waybill_catalog::version_requirement::Grammar::Maven, &version) {
                    bfs_seeds.push((group, resolved_artifact.clone(), version));
                }
            }
            if emit {
                direct_entries.push((dep.clone(), entry));
            }
        }

        // BFS the M2 cache from every direct-dep seed. Uses the unified
        // POM store for parent-chain lookups so BOM imports and
        // JAR-embedded parents resolve alongside on-disk cached poms.
        let (bfs_entries, walked) = bfs_transitive_poms_walked(
            &repo_cache,
            &pom_store,
            &bfs_seeds,
            Some(&project_eff),
            include_declared_deps,
            &source_path,
            Some(&on_disk_jar_coords),
        );

        // For each direct-dep entry, transplant the BFS's computed
        // `depends` onto it (the BFS walked this coord too) so direct
        // and transitive nodes share a consistent edge shape. Keep
        // the `source_type = "workspace"` marker.
        // Spec 1987 (research R4): a declared dependency takes its edges from
        // any POM the walk read, emitted or not (#2122), the host's under
        // `--maven-host-repository` included (#2121).
        walked_lists.extend(walked.keys().cloned());
        for (_dep, mut entry) in direct_entries {
            let key = entry.purl.as_str().to_string();
            if let Some(walk) = walked.get(&key) {
                entry.depends = walk.edges.clone();
                add_management_records(&mut entry.extra_annotations, walk.host_record());
            } else if entry.sbom_tier == Some(waybill_common::types::vocab::SbomTier::Source) {
                // Spec 1986 (research R2): no POM read, so no dependency list.
                // A walked list is decided after emission (`mark_unread_lists`).
                waybill_catalog::entry::DependenciesUnread::List.mark(&mut entry.extra_annotations);
            }
            if seen_purls.insert(key.clone()) {
                out.push(entry);
            } else if let Some(existing) = out.iter_mut().find(|e| e.purl.as_str() == key) {
                // #2086: another module declares the same coordinate; its pom
                // is cited. Spec 1982 (#2095): the scopes merge as any component
                // declared twice does, so the order files are read in does not
                // decide. (Safe now that a declaration without `<scope>` takes
                // its managed one: before, a merge widened guice's junit.)
                cite_source_paths(existing, &entry);
                merge_declared_scope(existing, &entry);
                // Spec 1984: every declaration's requirement is kept; two
                // ranges of one coordinate share its versionless package URL.
                for range in &entry.requirement_ranges {
                    if !existing.requirement_ranges.contains(range) {
                        existing.requirement_ranges.push(range.clone());
                    }
                }
            }
        }
        // Append the transitive entries (deduped against direct coords
        // via PURL so we never emit the same coord twice).
        for entry in bfs_entries {
            let key = entry.purl.as_str().to_string();
            if seen_purls.insert(key) {
                out.push(entry);
            }
        }
    }

    // Unconditional `.m2` cache walk — closes the coverage gap where
    // the scan finds no project `pom.xml` and no packed-JAR metadata
    // (e.g. shaded uber-JARs that strip `META-INF/maven/`, or
    // container images pre-warmed with a `.m2/repository/` but no
    // sources). Each cached `<artifact>-<version>.pom` seeds the BFS;
    // it then fetches each coord's pom from the cache, parses its
    // declared deps, and extends the transitive closure across the
    // full cache.
    //
    // Ordering matters: runs AFTER the pom.xml loop so any direct-dep
    // coord emitted as `source_type="workspace"` wins over the
    // cache-walker's `"transitive"` tagging via the `seen_purls`
    // dedup. JAR-meta emission below also wins since it runs after.
    //
    // Only rootfs-scoped roots are walked. Host-scoped roots
    // (`$HOME/.m2`, `$M2_REPO`, `$MAVEN_HOME`) are still used by
    // `read_pom` for BFS lookups but never walked wholesale — a dev
    // running waybill against a project fixture shouldn't drag every
    // artifact on their laptop into the output.
    // `cached_pom_coords` was populated earlier (before the pom.xml
    // loop) to build the on-disk coord index — reuse it as the BFS seed
    // list to avoid walking `.m2/repository/` twice per scan.
    let cache_seeds = cached_pom_coords;
    if !cache_seeds.is_empty() {
        tracing::info!(
            target: "waybill::scan_fs::package_db::maven",
            cache_seeds = cache_seeds.len(),
            "seeding Maven BFS from unconditional .m2 cache walk",
        );
        let cache_source_path = rootfs.to_string_lossy().into_owned();
        let (cache_entries, cache_walked) = bfs_transitive_poms_walked(
            &repo_cache,
            &pom_store,
            &cache_seeds,
            None,
            include_declared_deps,
            &cache_source_path,
            Some(&on_disk_jar_coords),
        );
        walked_lists.extend(cache_walked.into_keys());
        for entry in cache_entries {
            let key = entry.purl.as_str().to_string();
            if seen_purls.insert(key) {
                out.push(entry);
            }
        }
    }

    // Each JAR carries its own pom.properties (identity) and, when it's
    // non-shaded, its own pom.xml (declared deps). The coord index
    // `(group, artifact) -> version` tells us exactly which versions
    // are on disk, so a JAR's declared dep on `(g, a)` with no inline
    // version still resolves to a concrete edge target via whatever's
    // present locally. Deps with no matching JAR on disk are dropped
    // (honest: "this dep isn't here").
    //
    // `jar_meta` was populated earlier (before the project pom loop)
    // so its embedded pom.xml bytes already feed `pom_store`.
    let mut coord_index: HashMap<(String, String), String> = HashMap::new();
    for (_src, meta_list, _co_owned) in &jar_meta {
        for m in meta_list {
            coord_index
                .entry((m.coord.group_id.clone(), m.coord.artifact_id.clone()))
                .or_insert_with(|| m.coord.version.clone());
        }
    }
    for (source_path, meta_list, co_owned_by) in jar_meta {
        // First, find the primary coord's PURL (if any) so vendored
        // children in the same JAR can point their `parent_purl` at it.
        // A shade-plugin fat-jar has exactly one primary (is_primary ==
        // true, matched against the JAR filename's
        // `<artifactId>-<version>` stem in walk_jar_maven_meta) and N
        // vendored non-primary coords. A non-shaded simple JAR has a
        // single primary with no vendored children. A rare JAR with no
        // recognizable primary gets all coords emitted flat (no nesting
        // possible without a parent PURL to attach).
        let primary_purl: Option<String> = meta_list
            .iter()
            .find(|m| m.is_primary)
            .and_then(|m| {
                build_maven_purl(
                    &m.coord.group_id,
                    &m.coord.artifact_id,
                    &m.coord.version,
                )
            })
            .map(|p| p.as_str().to_string());

        for meta in &meta_list {
            // Resolve each declared dep against the disk-observed
            // coord index — use whatever version is actually here.
            // Drop test-scope unless include_dev; drop deps with no
            // matching JAR on disk (nothing to edge to).
            let followed = meta
                .declared_deps
                .iter()
                .filter(|d| is_transitive(d, None))
                .filter(|d| d.profile.is_none())
                .count();
            let depends: Vec<String> = meta
                .declared_deps
                .iter()
                // Spec 1985 (R1): a JAR's own dependencies, by Maven's scope table.
                .filter(|d| is_transitive(d, None))
                // Spec 1982 (#2088): a non-default profile's dependency is
                // not the artifact's.
                .filter(|d| d.profile.is_none())
                .filter_map(|d| {
                    let key = (d.group_id.clone(), d.artifact_id.clone());
                    // Spec 1985 (R3): the package URL of the version on disk.
                    let v = coord_index.get(&key)?;
                    build_maven_purl(&d.group_id, &d.artifact_id, v).map(|p| p.as_str().to_string())
                })
                .collect();
            // Scan-target filter (Fix B + M3): the primary coord of
            // the artifact being scanned is the SBOM subject, not a
            // dependency. It belongs in CDX's `metadata.component`,
            // not `components[]`. Vendored children of the same JAR
            // stay emitted with their `parent_purl` pointing at the
            // (now-absent) primary; the CDX builder's orphan-
            // fallback path at `builder.rs:build_components` demotes
            // them to top-level.
            //
            // Spec 1972 (#2022): which JAR is the scan's own build output,
            // and so its subject. Only in a directory scan, and only two
            // rules, both about the scan itself:
            //
            // 1. **Target-name match (Fix B).** The primary coordinate's
            //    artifactId equals the scan target's name, ignoring case.
            // 2. **The root's build output.** An unclaimed
            //    `<root>/target/<artifactId>-<version>.jar`.
            //
            // An image scan's subject is the image (#1170, chosen before the
            // coordinate is consulted), so there it takes none. The fat-JAR
            // and `Main-Class` rules (milestone 3, feature 007) are gone: in
            // a directory of many applications they made one application's
            // library the subject, and removed every other match from the
            // inventory too (8 JARs in a Homebrew Cellar).
            //
            // Only the first match is the subject and leaves the
            // components; a later one stays a component.
            if meta.is_primary && scan_mode == waybill_catalog::options::ScanMode::Path {
                let target_name_matches = scan_target_name
                    .map(|t| meta.coord.artifact_id.eq_ignore_ascii_case(t))
                    .unwrap_or(false);
                let jar = std::path::Path::new(&source_path);
                let is_root_build_output = co_owned_by.is_none()
                    && jar_is_root_target_output(jar, rootfs)
                    && jar_stem_matches_coord(jar, &meta.coord);
                if target_name_matches || is_root_build_output {
                    let reason = if target_name_matches { "target-name-match" } else { "root-target-dir" };
                    if scan_target_coord.is_none() {
                        tracing::debug!(
                            target: "waybill::scan_fs::package_db::maven",
                            artifact_id = %meta.coord.artifact_id,
                            version = %meta.coord.version,
                            reason = reason,
                            "the scan target's primary coordinate is the subject, not a component"
                        );
                        scan_target_coord = Some(ScanTargetCoord {
                            group: meta.coord.group_id.clone(),
                            artifact: meta.coord.artifact_id.clone(),
                            version: meta.coord.version.clone(),
                        });
                        continue;
                    }
                    tracing::debug!(
                        target: "waybill::scan_fs::package_db::maven",
                        artifact_id = %meta.coord.artifact_id,
                        reason = reason,
                        "a second scan-target match stays a component"
                    );
                }
            }
            // Primary coord stays top-level (parent_purl = None); every
            // other coord in the same JAR nests under the primary via
            // its parent_purl.
            let parent_purl = if meta.is_primary {
                None
            } else {
                primary_purl.clone()
            };
            // Spec 1986 (research R2): read when the JAR embeds its POM and
            // every dependency it follows has an edge (one with no JAR on
            // disk has none). `pom.properties` alone, or a distribution
            // sidecar, names the artifact and records no dependencies.
            let list_read = meta.pom_xml_bytes.is_some() && depends.len() == followed;
            let Some(mut entry) = jar_pom_to_entry(
                &meta.coord,
                depends,
                &source_path,
                meta.sidecar_hash.clone(),
                meta.archive_sha256.clone(),
                parent_purl,
                co_owned_by.clone(),
                meta.extra_annotations.clone(),
            ) else {
                continue;
            };
            if !list_read {
                waybill_catalog::entry::DependenciesUnread::List.mark(&mut entry.extra_annotations);
            }
            // Dedup-key includes parent_purl so the same (name, version)
            // coord vendored in two different fat-jars surfaces twice
            // (once nested under each parent) rather than collapsing
            // to one. CDX nested-components model is the intent.
            let key = format!(
                "{}#{}",
                entry.purl.as_str(),
                entry.parent_purl.as_deref().unwrap_or(""),
            );
            if seen_purls.insert(key) {
                out.push(entry);
            }
        }
        // Feature 009: emit shade-relocation ancestor entries for this
        // JAR. Requires a resolvable primary coord + PURL (pulled from
        // the inner loop's `primary_purl` computation above).
        if let Some(ancestors) = shade_ancestors_by_jar.remove(&source_path) {
            let primary_coord_opt = meta_list
                .iter()
                .find(|m| m.is_primary)
                .map(|m| m.coord.clone());
            match (primary_coord_opt, primary_purl.as_ref()) {
                (Some(primary_coord), Some(primary_purl_str)) => {
                    // FR-002b: drop ancestors whose bytecode isn't
                    // actually in the JAR. Needs the primary's
                    // group_id to suppress the unshaded-path check
                    // when ancestor and primary share a reactor.
                    let ancestors = filter_ancestors_by_bytecode_presence(
                        Path::new(&source_path),
                        &primary_coord.group_id,
                        ancestors,
                    );
                    if ancestors.is_empty() {
                        continue;
                    }
                    let ancestor_count = ancestors.len();
                    let before = out.len();
                    let mut seen_ancestor_keys: HashSet<String> = HashSet::new();
                    emit_shade_relocation_entries(
                        ancestors,
                        &primary_coord,
                        primary_purl_str,
                        co_owned_by.clone(),
                        &source_path,
                        &mut out,
                        &mut seen_ancestor_keys,
                    );
                    let emitted = out.len().saturating_sub(before);
                    if emitted > 0 {
                        tracing::info!(
                            target: "waybill::scan_fs::package_db::maven",
                            jar = %source_path,
                            parent = %primary_purl_str,
                            ancestors_parsed = ancestor_count,
                            emitted,
                            "shade-relocation ancestors emitted"
                        );
                    }
                }
                _ => {
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::maven",
                        jar = %source_path,
                        ancestors = ancestors.len(),
                        "skipping shade-relocation for JAR with no primary coord"
                    );
                }
            }
        }
    }

    // Feature 009: walk_for_maven skips dotdirs (`.m2/`) and caps at
    // depth 6, missing JARs cached at depth 8+ under
    // `.m2/repository/<g>/<a>/<v>/<a>-<v>.jar` (e.g.
    // surefire-shared-utils-3.2.2.jar). Add a dedicated pass that
    // walks those JARs strictly to extract shade-relocation ancestors
    // via `META-INF/DEPENDENCIES`. The primary coords for these JARs
    // are already emitted by the .m2 BFS walk above (as transitive);
    // we only need to attach shade children under them by parent_purl.
    {
        let already_seen: HashSet<PathBuf> = jar_files.iter().cloned().collect();
        let m2_jars = walk_m2_jars(&repo_cache);
        for jar_path in m2_jars {
            if already_seen.contains(&jar_path) {
                continue;
            }
            let Some(deps_bytes) =
                read_jar_entry_bytes(&jar_path, "META-INF/DEPENDENCIES")
            else {
                continue;
            };
            let ancestors = parse_dependencies_file(&deps_bytes);
            if ancestors.is_empty() {
                continue;
            }
            let meta = walk_jar_maven_meta(&jar_path);
            let Some(primary_meta) = meta.iter().find(|m| m.is_primary) else {
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::maven",
                    jar = %jar_path.display(),
                    ancestors = ancestors.len(),
                    "skipping shade-relocation for .m2 JAR with no primary coord"
                );
                continue;
            };
            // Spec FR-002b: only emit ancestors whose bytecode is
            // actually in the JAR. The .m2 cache is full of regular
            // JARs whose DEPENDENCIES are declared-only (not shaded);
            // emitting them would be false positives for vuln scanners.
            let ancestors = filter_ancestors_by_bytecode_presence(
                &jar_path,
                &primary_meta.coord.group_id,
                ancestors,
            );
            if ancestors.is_empty() {
                continue;
            }
            let Some(primary_purl) = build_maven_purl(
                &primary_meta.coord.group_id,
                &primary_meta.coord.artifact_id,
                &primary_meta.coord.version,
            ) else {
                continue;
            };
            let source_path = jar_path.to_string_lossy().into_owned();
            let primary_purl_str = primary_purl.as_str().to_string();
            let ancestor_count = ancestors.len();
            let before = out.len();
            let mut seen_ancestor_keys: HashSet<String> = HashSet::new();
            emit_shade_relocation_entries(
                ancestors,
                &primary_meta.coord,
                &primary_purl_str,
                None, // .m2 cache JARs aren't claimed by OS package-db
                &source_path,
                &mut out,
                &mut seen_ancestor_keys,
            );
            let emitted = out.len().saturating_sub(before);
            if emitted > 0 {
                tracing::info!(
                    target: "waybill::scan_fs::package_db::maven",
                    jar = %source_path,
                    parent = %primary_purl_str,
                    ancestors_parsed = ancestor_count,
                    emitted,
                    "shade-relocation ancestors emitted (.m2)"
                );
            }
        }
    }

    // Milestone 070 — Phase A: maven main-module emission per FR-001.
    // Walks top-level pom.xml files (skipping install-state paths
    // like target/, .m2/), builds an inheritance context, resolves
    // GAV via property substitution + parent inheritance, emits
    // one main-module per resolved POM. Augment-existing-or-emit-
    // new pattern mirrors cargo (064) / npm (066) / pip (068) /
    // gem (069). Multi-module reactor builds emit per-submodule
    // (FR-002) via the parent's <modules> traversal.
    let mut main_modules_emitted = 0usize;
    // T039 (2026-08-23): filter pilot-collected `pom_files` for the
    // main-module emission pass to match legacy `find_top_level_poms`
    // semantics (skip target/ + .m2/ ancestors). `pom_files` includes
    // target/ subtree entries because maven's `descend_into: [target]`
    // opens that dir for the jar walker — but main-module emission
    // must not see shadow poms under target/ (per
    // `scan_maven_install_state_paths_skipped`). Ancestor-path filter
    // mirrors legacy `find_top_level_poms:4071` skip set: `target`,
    // `.m2`, `node_modules`, `vendor`.
    let pom_paths: Vec<PathBuf> = pom_files
        .iter()
        .filter(|p| {
            !p.ancestors().any(|a| {
                a.file_name()
                    .and_then(|n| n.to_str())
                    .map(|name| {
                        matches!(name, "target" | ".m2" | "node_modules" | "vendor")
                    })
                    .unwrap_or(false)
            })
        })
        .cloned()
        .collect();
    let inheritance_ctx = MavenInheritanceContext::build_from_poms(&pom_paths);
    for pom_path in &pom_paths {
        let Some(doc) = inheritance_ctx.doc_for_path(pom_path) else {
            continue;
        };
        let Some(mut synthesized) =
            build_maven_main_module_entry(pom_path, doc, &inheritance_ctx)
        else {
            continue;
        };
        // Spec 1985 (R3, #1235, #2028): by package URL, at the versions its
        // declarations resolved, so an edge reaches a reactor module only at
        // the module's own version, and a merged project keeps every edge.
        if let Some(purls) = declared_purls.get(pom_path) {
            synthesized.depends = purls.clone();
        }
        let purl_key = synthesized.purl.as_str().to_string();
        if let Some(existing) = out.iter_mut().find(|e| e.purl.as_str() == purl_key) {
            // #2086: the module's own directory, beside the poms that depend
            // on it. Without it the module cited only a dependent's pom.
            cite_source_paths(existing, &synthesized);
            for (k, v) in synthesized.extra_annotations.iter() {
                existing
                    .extra_annotations
                    .entry(k.clone())
                    .or_insert_with(|| v.clone());
            }
            // Spec 1986 (research R1): the module's own `pom.xml` was read.
            existing.extra_annotations.remove(waybill_catalog::entry::DEPENDENCIES_UNREAD_KEY);
            existing.parent_purl = None;
            let existing_deps: HashSet<String> =
                existing.depends.iter().cloned().collect();
            for d in &synthesized.depends {
                if !existing_deps.contains(d) {
                    existing.depends.push(d.clone());
                }
            }
            if existing.sbom_tier.is_none() {
                existing.sbom_tier = synthesized.sbom_tier;
            }
            main_modules_emitted += 1;
        } else {
            out.push(synthesized);
            main_modules_emitted += 1;
        }
    }
    let dedup_drops = dedup_maven_main_modules_by_purl(&mut out);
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
            target: "waybill::scan_fs::package_db::maven",
            count = dedup_drops.len(),
            example_purl = %example_purl,
            kept = %kept_path,
            dropped = ?dropped_paths,
            "maven: deduped same-PURL pom.xml files",
        );
    }
    if main_modules_emitted > 0 {
        tracing::info!(
            target: "waybill::scan_fs::package_db::maven",
            rootfs = %rootfs.display(),
            main_modules_emitted,
            same_purl_duplicates_dropped = dedup_drops.len(),
            "maven: emitted main-module components",
        );
    }

    if !out.is_empty() {
        tracing::info!(
            target: "waybill::scan_fs::package_db::maven",
            rootfs = %rootfs.display(),
            entries = out.len(),
            "parsed Maven coordinates",
        );
    }
    // Feature 009 summary: count shade-relocation entries emitted this
    // scan. Low-signal when zero; useful on multi-JAR Java images.
    let shade_count = out
        .iter()
        .filter(|e| e.shade_relocation == Some(true))
        .count();
    if shade_count > 0 {
        let jar_count = out
            .iter()
            .filter(|e| e.shade_relocation == Some(true))
            .map(|e| e.source_path.clone())
            .collect::<HashSet<_>>()
            .len();
        tracing::info!(
            target: "waybill::scan_fs::package_db::maven",
            rootfs = %rootfs.display(),
            emitted = shade_count,
            jars = jar_count,
            "maven shade-relocation scan: emitted N ancestor coords across M JARs"
        );
    }
    // Spec 1985 (FR-011, R8): a component a local repository inside the tree
    // holds cites its JAR there, which the cataloger then claims. One only the
    // repository walk emitted named the scan root itself as its source (the
    // walk's placeholder), which reached the document as the root's absolute
    // path; it cites the JAR instead.
    let root_source = rootfs.to_string_lossy().into_owned();
    for entry in out.iter_mut() {
        let Some(group) = entry.purl.namespace().map(str::to_string) else {
            continue;
        };
        if entry.version.is_empty() {
            continue;
        }
        if let Some(jar) = repo_cache.rootfs_jar_path(&group, &entry.name, &entry.version) {
            let jar = jar.to_string_lossy().into_owned();
            if entry.source_path == root_source {
                entry.source_path = jar;
            } else if entry.source_path != jar && !entry.extra_source_paths.contains(&jar) {
                entry.extra_source_paths.push(jar);
            }
        }
    }
    mark_unread_lists(&mut out, &walked_lists);
    name_unemitted_depends(&mut out);
    // Spec 1985 (FR-009): each affected dependency's C151 says the lookup
    // failed; the scan says how many POMs it left unresolved, once.
    let failures = repo_cache.online_failures();
    if failures > 0 {
        tracing::warn!(target: "waybill::scan_fs::package_db::maven", failures, "maven: {failures} parent or BOM POM(s) left unresolved: the deps.dev lookup failed");
    }
    (out, scan_target_coord, unread)
}

/// Spec 1987 (FR-008, research R6): a list the walk read counts as read only
/// when every edge reaches a component this reader emitted. Decided once,
/// after emission, for each entry whose edges came from a POM the walk read.
fn mark_unread_lists(out: &mut [PackageDbEntry], walked_lists: &HashSet<String>) {
    let emitted: HashSet<String> = out.iter().map(|e| e.purl.as_str().to_string()).collect();
    for entry in out.iter_mut() {
        if !walked_lists.contains(entry.purl.as_str()) {
            continue;
        }
        if entry.depends.iter().any(|d| !emitted.contains(d.as_str())) {
            waybill_catalog::entry::DependenciesUnread::List.mark(&mut entry.extra_annotations);
        }
    }
}

/// Spec 1985 (R3): a Maven `depends` entry names a package URL, which the
/// scan-wide resolver matches exactly. One that nothing in this reader's
/// output emitted (a walked child with no JAR, a declaration skipped in an
/// image scan) becomes `group:artifact`, the name it was before, so it
/// resolves as it did then.
fn name_unemitted_depends(out: &mut [PackageDbEntry]) {
    let emitted: HashSet<String> = out.iter().map(|e| e.purl.as_str().to_string()).collect();
    for entry in out.iter_mut() {
        for dep in entry.depends.iter_mut() {
            if !dep.starts_with("pkg:maven/") || emitted.contains(dep.as_str()) {
                continue;
            }
            if let Ok(purl) = Purl::new(dep) {
                if let Some(group) = purl.namespace() {
                    *dep = format!("{group}:{}", purl.name());
                }
            }
        }
        let mut seen: HashSet<String> = HashSet::new();
        entry.depends.retain(|d| seen.insert(d.clone()));
    }
}

/// Milestone 114: delegates to `scan_fs::walk::safe_walk`.
///
/// Yields two output Vecs (poms + jars) via the same descent. The
/// visit callback dispatches on file extension/name; the helper's
/// max_depth governs both.
#[allow(dead_code)] // T039: kept for the legacy `read_with_claims` code path that's no longer called from read_all.
fn find_maven_artifacts(
    rootfs: &Path,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut poms = Vec::new();
    let mut jars = Vec::new();
    let cfg = waybill_catalog::walk::WalkConfig {
        max_depth: MAX_PROJECT_ROOT_DEPTH,
        should_skip: &|candidate: &Path, _rootfs: &Path| -> bool {
            candidate
                .file_name()
                .and_then(|s| s.to_str())
                .map(should_skip_descent)
                .unwrap_or(true)
        },
        exclude_set,
    };
    // T039 (2026-08-23): resolved via contract C10 `descend_into` API
    // extension. Production path uses `run_shared_walker_pilot` +
    // `maven::finalize()`; this legacy safe_walk fires only for the
    // `#[allow(dead_code)]` `read_with_claims` shim (test callers).
    waybill_catalog::walk::safe_walk(rootfs, &cfg, |path| {
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                let name_lower = name.to_ascii_lowercase();
                if name_lower == "pom.xml" {
                    poms.push(path.to_path_buf());
                } else if name_lower.ends_with(".jar")
                    || name_lower.ends_with(".war")
                    || name_lower.ends_with(".ear")
                {
                    jars.push(path.to_path_buf());
                }
            }
        }
    });
    (poms, jars)
}

fn should_skip_descent(name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }
    matches!(
        name,
        "node_modules" | "vendor" | "target/classes" | "dist" | "__pycache__"
    )
}

// ---------------------------------------------------------------------------
// Milestone 070 — maven source-tree main-module component
// ---------------------------------------------------------------------------

/// Record describing a duplicate main-module dropped during dedup,
/// returned in batch from `dedup_maven_main_modules_by_purl` for
/// caller-side `tracing::warn!` emission.
#[derive(Debug, Clone)]
pub struct MavenDroppedDuplicate {
    pub purl: String,
    pub kept_path: String,
    pub dropped_path: String,
}

/// Result of property substitution per FR-012.
#[derive(Debug, Clone)]
enum PropertyResolution {
    /// No `${...}` markers — used as-is.
    Literal(String),
    /// `${...}` resolved to a real value.
    Resolved(String),
    /// `${...}` could not be resolved — emit verbatim + warn.
    Unresolved(String),
}

/// Walk `rootfs` for top-level `pom.xml` files. Excludes
/// install-state paths (`target/`, `.m2/`, `node_modules/`,
/// `vendor/`) per FR-003. Output is alphabetically sorted for
/// cross-host determinism.
/// Milestone 114: delegates to `scan_fs::walk::safe_walk`. Output is
/// sorted lex by path to preserve pre-114 deterministic discovery
/// order.
///
/// T039 (2026-08-23): retained as `#[allow(dead_code)]` for FR-004
/// coexistence. Production path derives the target-filtered pom set
/// from pilot-collected `pom_files` via ancestor-path filter inside
/// `finalize` (equivalent semantic).
#[allow(dead_code)]
fn find_top_level_poms(
    rootfs: &Path,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let cfg = waybill_catalog::walk::WalkConfig {
        max_depth: MAX_PROJECT_ROOT_DEPTH,
        should_skip: &|candidate: &Path, _rootfs: &Path| -> bool {
            let Some(name) = candidate.file_name().and_then(|s| s.to_str()) else {
                return true;
            };
            should_skip_descent(name)
                || matches!(name, "target" | ".m2" | "node_modules" | "vendor")
        },
        exclude_set,
    };
    waybill_catalog::walk::safe_walk(rootfs, &cfg, |path| {
        if path.is_file() && path.file_name().and_then(|s| s.to_str()) == Some("pom.xml") {
            out.push(path.to_path_buf());
        }
    });
    out.sort();
    out
}

/// Pre-parsed POMs keyed by absolute path (for `doc_for_path`
/// lookup) AND by `(groupId, artifactId, version)` self_coord (for
/// inheritance resolution when a child references its parent's
/// GAV).
pub struct MavenInheritanceContext {
    by_path: HashMap<PathBuf, PomXmlDocument>,
    by_coord: HashMap<(String, String, String), PomXmlDocument>,
}

impl MavenInheritanceContext {
    fn build_from_poms(pom_paths: &[PathBuf]) -> Self {
        let mut by_path = HashMap::new();
        let mut by_coord = HashMap::new();
        for path in pom_paths {
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            let doc = parse_pom_xml(&bytes);
            if let Some(coord) = doc.self_coord.clone() {
                by_coord.insert(coord, doc.clone());
            }
            by_path.insert(path.clone(), doc);
        }
        Self { by_path, by_coord }
    }

    fn doc_for_path(&self, path: &Path) -> Option<&PomXmlDocument> {
        self.by_path.get(path)
    }

    /// Look up the parent POM document for a given child's
    /// `<parent>` block. Used for property substitution when the
    /// child references `${parent.version}` etc.
    fn parent_doc(&self, child: &PomXmlDocument) -> Option<&PomXmlDocument> {
        child
            .parent_coord
            .as_ref()
            .and_then(|coord| self.by_coord.get(coord))
    }
}

/// Resolve a single string value containing one or more `${...}`
/// property references per FR-012.
fn resolve_pom_property_value(
    raw: &str,
    self_doc: &PomXmlDocument,
    parent_doc: Option<&PomXmlDocument>,
) -> PropertyResolution {
    if !raw.contains("${") {
        return PropertyResolution::Literal(raw.to_string());
    }
    let mut result = String::with_capacity(raw.len());
    let mut all_resolved = true;
    let mut cursor = raw;
    while let Some(start) = cursor.find("${") {
        result.push_str(&cursor[..start]);
        let after_start = &cursor[start + 2..];
        let Some(end) = after_start.find('}') else {
            // Malformed — leave as-is.
            result.push_str(&cursor[start..]);
            return PropertyResolution::Unresolved(result);
        };
        let key = &after_start[..end];
        let resolved = match key {
            "project.groupId" => self_doc
                .self_coord
                .as_ref()
                .map(|c| c.0.clone())
                .or_else(|| {
                    self_doc.parent_coord.as_ref().map(|c| c.0.clone())
                }),
            "project.artifactId" => self_doc
                .self_coord
                .as_ref()
                .map(|c| c.1.clone())
                .or_else(|| self_doc.self_artifact_id.clone()),
            // Milestone 092: prefer self_version when it's a literal,
            // skip it when it's a placeholder (e.g., child POM with
            // `<version>${project.version}</version>` — using
            // self_version would be circular). Fall through to
            // parent_coord.2 (Maven's documented inheritance: a child
            // that declares `<version>${project.version}</version>`
            // resolves to the parent's version).
            "project.version" => self_doc
                .self_coord
                .as_ref()
                .map(|c| c.2.clone())
                .or_else(|| {
                    self_doc
                        .self_version
                        .as_ref()
                        .filter(|v| !v.contains("${"))
                        .cloned()
                })
                .or_else(|| {
                    self_doc.parent_coord.as_ref().map(|c| c.2.clone())
                }),
            "parent.groupId" => self_doc.parent_coord.as_ref().map(|c| c.0.clone()),
            "parent.version" => self_doc.parent_coord.as_ref().map(|c| c.2.clone()),
            other => self_doc
                .properties
                .get(other)
                .cloned()
                .or_else(|| {
                    parent_doc
                        .and_then(|p| p.properties.get(other))
                        .cloned()
                }),
        };
        if let Some(value) = resolved.filter(|s| !s.is_empty()) {
            result.push_str(&value);
        } else {
            // Couldn't resolve — leave verbatim with the ${} markers.
            result.push_str("${");
            result.push_str(key);
            result.push('}');
            all_resolved = false;
        }
        cursor = &after_start[end + 1..];
    }
    result.push_str(cursor);
    if all_resolved {
        PropertyResolution::Resolved(result)
    } else {
        PropertyResolution::Unresolved(result)
    }
}

/// Spec 1982 (#2095): `into` takes the merge of both declarations' scopes, by
/// the deduplicator's rule for a Maven coordinate (spec 1983 moved the Maven
/// rank there, `merge_scope_for`, so it lives once): optional ranks just
/// below runtime. C122 says why a component is optional: it follows the
/// declaration that made the merge optional, and goes when the merge is not.
fn merge_declared_scope(into: &mut PackageDbEntry, from: &PackageDbEntry) {
    use waybill_common::resolution::LifecycleScope::Optional;
    const DERIVATION: &str = "waybill:optional-derivation";
    let merged = waybill_catalog::scope_merge::merge_scope_for("maven", into.lifecycle_scope, from.lifecycle_scope);
    if merged == Some(Optional) && into.lifecycle_scope != Some(Optional) {
        if let Some(d) = from.extra_annotations.get(DERIVATION) {
            into.extra_annotations.insert(DERIVATION.to_string(), d.clone());
        }
    }
    into.lifecycle_scope = merged;
    if merged != Some(Optional) {
        into.extra_annotations.remove(DERIVATION);
    }
}

/// #2086: add `from`'s source paths to `into`'s, once each.
fn cite_source_paths(into: &mut PackageDbEntry, from: &PackageDbEntry) {
    for p in std::iter::once(&from.source_path).chain(&from.extra_source_paths) {
        if !p.is_empty() && *p != into.source_path && !into.extra_source_paths.contains(p) {
            into.extra_source_paths.push(p.clone());
        }
    }
}

/// Build the maven main-module entry for a single top-level
/// `pom.xml`. Per FR-001:
/// 1. Use `doc.self_coord` if all three GAV components are present.
/// 2. Fall back to `<parent>` block for missing groupId / version.
/// 3. Resolve `${...}` property substitution.
/// 4. Skip emission silently if `<artifactId>` cannot be resolved.
fn build_maven_main_module_entry(
    pom_path: &Path,
    doc: &PomXmlDocument,
    ctx: &MavenInheritanceContext,
) -> Option<PackageDbEntry> {
    let parent_doc = ctx.parent_doc(doc);
    // Issue #954 — the project's own declared license, from
    // `<project>/<licenses>/<license>/<name>` (already parsed by m131).
    //
    // Falls back to the parent POM when the child declares none: the POM
    // reference names `licenses` among the elements inherited from a parent,
    // so an unstated child license is inherited rather than absent (FR-011a).
    //
    // Joined with conjunction. The POM reference documents nothing about how
    // several `<license>` entries combine, so this is waybill's inference and
    // is recorded as such (FR-010a) — conjunction over-states the obligation
    // rather than under-stating it.
    let declared_terms: &[String] = if !doc.licenses.is_empty() {
        doc.licenses.as_slice()
    } else {
        parent_doc.map(|p| p.licenses.as_slice()).unwrap_or(&[])
    };
    let declared_license =
        declared_license::resolve_many(declared_terms, LicenseJoin::Conjunction, pom_path);
    // Resolve groupId: self → parent block.
    let raw_group = doc
        .self_coord
        .as_ref()
        .map(|c| c.0.clone())
        .or_else(|| doc.parent_coord.as_ref().map(|c| c.0.clone()))?;
    let raw_artifact = doc
        .self_coord
        .as_ref()
        .map(|c| c.1.clone())
        .or_else(|| doc.self_artifact_id.clone())?;
    // Milestone 092 / FR-001: prefer the project's own <version>
    // (captured via `self_version` independent of self_coord) over
    // the parent's version. Without this, a pom that omits
    // project-level <groupId> but declares its own <version> would
    // have `self_coord = None` and fall through to `parent_coord.2`
    // — emitting the parent's version as the project's version.
    // See specs/092-fix-maven-version-extract/research.md §1.
    let raw_version = doc
        .self_coord
        .as_ref()
        .map(|c| c.2.clone())
        .or_else(|| doc.self_version.clone())
        .or_else(|| doc.parent_coord.as_ref().map(|c| c.2.clone()))?;
    let mut warned_unresolved = false;
    let mut resolve = |raw: &str| -> String {
        match resolve_pom_property_value(raw, doc, parent_doc) {
            PropertyResolution::Literal(s) | PropertyResolution::Resolved(s) => s,
            PropertyResolution::Unresolved(s) => {
                warned_unresolved = true;
                s
            }
        }
    };
    let group = resolve(&raw_group);
    let artifact = resolve(&raw_artifact);
    let version = resolve(&raw_version);
    if warned_unresolved {
        tracing::warn!(
            target: "waybill::scan_fs::package_db::maven",
            pom = %pom_path.display(),
            "maven: unresolved property in main-module GAV — emitting verbatim placeholder",
        );
    }
    if group.is_empty() || artifact.is_empty() || version.is_empty() {
        return None;
    }
    let purl = build_maven_purl(&group, &artifact, &version)?;
    let manifest_dir = pom_path.parent()?;
    let source_path = format!("path+file://{}", manifest_dir.display());
    let mut extra_annotations: std::collections::BTreeMap<String, serde_json::Value> =
        Default::default();
    extra_annotations.insert(
        "waybill:component-role".to_string(),
        serde_json::Value::String("main-module".to_string()),
    );

    // Milestone 116 — produces-binaries extraction per FR-009 (maven).
    // The shade-plugin and jar-plugin's `<finalName>` configuration
    // names the produced JAR. Per spec clarification Q2, the extractor
    // emits the canonical extensionless name (no `.jar`); the binder's
    // FR-002 `.jar`-suffix tolerance handles the image-side
    // `pkg:generic/baz.jar` translation.
    if let Ok(pom_bytes) = std::fs::read(pom_path) {
        let mut binary_candidates: Vec<String> = Vec::new();
        for plugin_artifact in ["maven-shade-plugin", "maven-jar-plugin"] {
            if let Some(name) =
                extract_pom_plugin_final_name(&pom_bytes, plugin_artifact)
            {
                let trimmed = name
                    .strip_suffix(".jar")
                    .unwrap_or(&name)
                    .to_string();
                if !trimmed.is_empty() {
                    binary_candidates.push(trimmed);
                }
            }
        }
        waybill_catalog::produces_binaries::stamp_into_annotations(
            &mut extra_annotations,
            binary_candidates,
        );
    }

    // Direct deps from <dependencies> block per FR-007. The dep's
    // groupId:artifactId becomes the depend name; the existing
    // edge-emission machinery resolves them via name_to_purl.
    // Spec 1981: the expanded coordinate, as the dependency's own entry
    // carries; an unexpandable one has no entry to edge to.
    let depends: Vec<String> = doc
        .dependencies
        .iter()
        .filter_map(|d| resolved_dep_coord(d, doc).map(|(g, a)| format!("{g}:{a}")))
        .collect();
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: artifact,
        version,
        arch: None,
        source_path,
        depends,
        maintainer: None,
        licenses: declared_license.into_licenses(),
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
    })
}

/// Dedup main-module entries by PURL (C40-tag-driven). Mirrors
/// cargo (064 T010) / npm / pip / gem patterns.
pub fn dedup_maven_main_modules_by_purl(
    entries: &mut Vec<PackageDbEntry>,
) -> Vec<MavenDroppedDuplicate> {
    let mut dropped: Vec<MavenDroppedDuplicate> = Vec::new();
    let mut seen: HashMap<String, String> = HashMap::new();
    let mut keep: Vec<PackageDbEntry> = Vec::with_capacity(entries.len());
    for entry in std::mem::take(entries) {
        let is_main = entry
            .extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str())
            == Some("main-module");
        if !is_main {
            keep.push(entry);
            continue;
        }
        let purl = entry.purl.as_str().to_string();
        if let Some(kept_path) = seen.get(&purl) {
            dropped.push(MavenDroppedDuplicate {
                purl: purl.clone(),
                kept_path: kept_path.clone(),
                dropped_path: entry.source_path.clone(),
            });
        } else {
            seen.insert(purl, entry.source_path.clone());
            keep.push(entry);
        }
    }
    *entries = keep;
    dropped
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn write_jar_with_entries(entries: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let tmp = tempfile::NamedTempFile::with_suffix(".jar").unwrap();
        let file = std::fs::File::create(tmp.path()).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::FileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, body) in entries {
            zip.start_file(*name, options).unwrap();
            use std::io::Write;
            zip.write_all(body).unwrap();
        }
        zip.finish().unwrap();
        tmp
    }

    #[test]
    fn root_target_output_is_the_roots_own_target_directory() {
        let root = std::path::Path::new("/opt/javaapp");
        assert!(jar_is_root_target_output(
            std::path::Path::new("/opt/javaapp/target/sbom-fixture-1.0.0.jar"),
            root
        ));
    }

    /// Spec 1972: a nested project's `target/`, a JAR deeper inside
    /// `target/`, a directory merely named like one, and a JAR outside the
    /// root are not the scan's build output.
    #[test]
    fn root_target_output_rejects_other_paths() {
        let root = std::path::Path::new("/opt/javaapp");
        for jar in [
            "/opt/javaapp/sub/target/x-1.0.jar",
            "/opt/javaapp/target/classes/x-1.0.jar",
            "/opt/javaapp/target-bundle/x-1.0.jar",
            "/opt/javaapp/x-1.0.jar",
            "/usr/share/java/target/guava.jar",
        ] {
            assert!(!jar_is_root_target_output(std::path::Path::new(jar), root), "{jar}");
        }
    }

    #[test]
    fn stem_matches_coord_canonical() {
        let coord = PomProperties {
            group_id: "com.example".to_string(),
            artifact_id: "sbom-fixture".to_string(),
            version: "1.0.0".to_string(),
        };
        assert!(jar_stem_matches_coord(
            std::path::Path::new("/opt/javaapp/target/sbom-fixture-1.0.0.jar"),
            &coord,
        ));
    }

    #[test]
    fn stem_matches_coord_rejects_mismatched_names() {
        let coord = PomProperties {
            group_id: "com.example".to_string(),
            artifact_id: "sbom-fixture".to_string(),
            version: "1.0.0".to_string(),
        };
        // Different artifactId.
        assert!(!jar_stem_matches_coord(
            std::path::Path::new("/opt/app/target/other-library-1.0.0.jar"),
            &coord,
        ));
        // Different version.
        assert!(!jar_stem_matches_coord(
            std::path::Path::new("/opt/app/target/sbom-fixture-2.0.0.jar"),
            &coord,
        ));
        // Trailing classifier (e.g. `-jar-with-dependencies`) —
        // intentionally does NOT match. The broader fat-jar
        // heuristic handles those.
        assert!(!jar_stem_matches_coord(
            std::path::Path::new(
                "/opt/app/target/sbom-fixture-1.0.0-jar-with-dependencies.jar"
            ),
            &coord,
        ));
    }

    #[test]
    fn parses_minimal_pom() {
        let pom = r#"<?xml version="1.0"?>
<project>
  <groupId>com.example</groupId>
  <artifactId>app</artifactId>
  <version>1.2.3</version>
</project>"#;
        let doc = parse_pom_xml(pom.as_bytes());
        assert_eq!(
            doc.self_coord,
            Some((
                "com.example".to_string(),
                "app".to_string(),
                "1.2.3".to_string(),
            ))
        );
    }

    /// Milestone 092 / FR-001: project's own `<version>` MUST be
    /// captured even when project-level `<groupId>` is omitted (the
    /// commons-lang3 / typical-Apache-project shape, where the child
    /// inherits groupId from `<parent>`). Pre-092, `self_v` was
    /// captured locally but discarded by the constructor at line 703
    /// (which gates on BOTH self_g + self_a being present); the new
    /// `self_version` field exposes it independently of `self_coord`.
    #[test]
    fn parse_pom_xml_extracts_self_version_when_groupid_inherited() {
        // Commons-lang3 shape — exact bug-trigger fixture.
        let pom = r#"<?xml version="1.0" encoding="UTF-8"?>
<project>
  <parent>
    <groupId>org.apache.commons</groupId>
    <artifactId>commons-parent</artifactId>
    <version>64</version>
  </parent>
  <modelVersion>4.0.0</modelVersion>
  <artifactId>commons-lang3</artifactId>
  <version>3.14.0</version>
</project>"#;
        let doc = parse_pom_xml(pom.as_bytes());
        // self_coord remains None because project-level <groupId> is
        // absent (constructor at line 703 requires both g and a).
        assert_eq!(doc.self_coord, None);
        assert_eq!(
            doc.self_artifact_id,
            Some("commons-lang3".to_string())
        );
        // The new field — captures the project's own version even
        // though self_coord is None. THIS is the milestone-092 fix.
        assert_eq!(doc.self_version, Some("3.14.0".to_string()));
        assert_eq!(
            doc.parent_coord,
            Some((
                "org.apache.commons".to_string(),
                "commons-parent".to_string(),
                "64".to_string(),
            ))
        );
    }

    /// Milestone 092: when project-level `<version>` is absent (full
    /// inheritance — child relies on parent's version), `self_version`
    /// stays None so `build_maven_main_module_entry` falls through to
    /// `parent_coord.2` per FR-002.
    #[test]
    fn parse_pom_xml_self_version_is_none_when_project_version_absent() {
        let pom = r#"<?xml version="1.0" encoding="UTF-8"?>
<project>
  <parent>
    <groupId>com.example</groupId>
    <artifactId>parent</artifactId>
    <version>1.0</version>
  </parent>
  <artifactId>child</artifactId>
</project>"#;
        let doc = parse_pom_xml(pom.as_bytes());
        assert_eq!(doc.self_coord, None);
        assert_eq!(doc.self_version, None);
        assert_eq!(doc.self_artifact_id, Some("child".to_string()));
        assert_eq!(
            doc.parent_coord,
            Some(("com.example".to_string(), "parent".to_string(), "1.0".to_string()))
        );
    }

    /// Milestone 092: fully-populated project-level GAV continues to
    /// populate self_coord AND self_version (additive — no behavior
    /// change for the pre-092 happy path).
    #[test]
    fn parse_pom_xml_self_version_populated_alongside_self_coord() {
        let pom = r#"<?xml version="1.0" encoding="UTF-8"?>
<project>
  <groupId>com.example</groupId>
  <artifactId>app</artifactId>
  <version>1.2.3</version>
</project>"#;
        let doc = parse_pom_xml(pom.as_bytes());
        assert_eq!(
            doc.self_coord,
            Some(("com.example".to_string(), "app".to_string(), "1.2.3".to_string()))
        );
        assert_eq!(doc.self_version, Some("1.2.3".to_string()));
    }

    #[test]
    fn parses_dependencies_block() {
        let pom = r#"<?xml version="1.0"?>
<project>
  <groupId>g</groupId>
  <artifactId>a</artifactId>
  <version>1.0</version>
  <dependencies>
    <dependency>
      <groupId>com.google.guava</groupId>
      <artifactId>guava</artifactId>
      <version>32.1.3-jre</version>
    </dependency>
    <dependency>
      <groupId>junit</groupId>
      <artifactId>junit</artifactId>
      <version>4.13.2</version>
      <scope>test</scope>
    </dependency>
  </dependencies>
</project>"#;
        let doc = parse_pom_xml(pom.as_bytes());
        assert_eq!(doc.dependencies.len(), 2);
        let guava = doc
            .dependencies
            .iter()
            .find(|d| d.artifact_id == "guava")
            .unwrap();
        assert_eq!(guava.version.as_deref(), Some("32.1.3-jre"));
        let junit = doc
            .dependencies
            .iter()
            .find(|d| d.artifact_id == "junit")
            .unwrap();
        assert_eq!(junit.scope.as_deref(), Some("test"));
    }

    #[test]
    fn property_resolver_replaces_project_version() {
        let doc = PomXmlDocument {
            self_coord: Some(("g".into(), "a".into(), "1.2.3".into())),
            ..Default::default()
        };
        let v = resolve_maven_property("${project.version}", &doc);
        assert_eq!(v, MavenVersion::Resolved("1.2.3".to_string()));
    }

    #[test]
    fn property_resolver_replaces_user_property() {
        let mut doc = PomXmlDocument::default();
        doc.properties.insert("guava.version".into(), "32.1.3-jre".into());
        let v = resolve_maven_property("${guava.version}", &doc);
        assert_eq!(v, MavenVersion::Resolved("32.1.3-jre".to_string()));
    }

    #[test]
    fn property_resolver_returns_placeholder_when_unresolvable() {
        let doc = PomXmlDocument::default();
        let v = resolve_maven_property("${nobody.set.this}", &doc);
        assert_eq!(
            v,
            MavenVersion::Placeholder("${nobody.set.this}".to_string())
        );
    }

    #[test]
    fn parses_pom_properties_file() {
        let body = "#Generated by Maven\nversion=32.1.3\ngroupId=com.google.guava\nartifactId=guava\n";
        let p = parse_pom_properties(body).unwrap();
        assert_eq!(p.group_id, "com.google.guava");
        assert_eq!(p.artifact_id, "guava");
        assert_eq!(p.version, "32.1.3");
    }

    #[test]
    fn parse_pom_properties_rejects_unresolved_placeholder() {
        // Some RPM-packaged Maven JARs (Fedora's /usr/share/java/*.jar)
        // ship pom.properties with unresolved build-time placeholders.
        // Emitting these would yield `pkg:maven/g/a@${project.version}`
        // garbage PURLs.
        let body = "version=${project.version}\ngroupId=org.apache.commons\nartifactId=commons-io\n";
        assert!(parse_pom_properties(body).is_none());
    }

    #[test]
    fn parse_pom_properties_rejects_empty_version() {
        let body = "version=\ngroupId=org.apache.commons\nartifactId=commons-io\n";
        assert!(parse_pom_properties(body).is_none());
    }

    #[test]
    fn parse_pom_properties_rejects_nested_placeholder() {
        // Nested or compound placeholders like `${foo}-SNAPSHOT` are
        // still unresolved — guard matches the `${` substring anywhere
        // in the version.
        let body = "version=${foo}-SNAPSHOT\ngroupId=g\nartifactId=a\n";
        assert!(parse_pom_properties(body).is_none());
    }

    // --- JAR-embedded pom.xml walker -----------------------------------

    fn write_jar(
        path: &Path,
        entries: &[(&str, &[u8])],
    ) {
        use std::io::Write;
        let file = std::fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::FileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, body) in entries {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(body).unwrap();
        }
        zip.finish().unwrap();
    }

    fn pom_properties(g: &str, a: &str, v: &str) -> Vec<u8> {
        format!("#Generated by Maven\ngroupId={g}\nartifactId={a}\nversion={v}\n").into_bytes()
    }

    fn pom_xml_with_deps(g: &str, a: &str, v: &str, deps: &[(&str, &str, &str)]) -> Vec<u8> {
        let mut xml = format!(
            "<?xml version=\"1.0\"?><project><groupId>{g}</groupId><artifactId>{a}</artifactId><version>{v}</version>"
        );
        if !deps.is_empty() {
            xml.push_str("<dependencies>");
            for (dg, da, dv) in deps {
                xml.push_str(&format!(
                    "<dependency><groupId>{dg}</groupId><artifactId>{da}</artifactId><version>{dv}</version></dependency>"
                ));
            }
            xml.push_str("</dependencies>");
        }
        xml.push_str("</project>");
        xml.into_bytes()
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_jar_collects_coord_and_embedded_deps() {
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("guava.jar");
        write_jar(
            &jar,
            &[
                (
                    "META-INF/maven/com.google.guava/guava/pom.properties",
                    &pom_properties("com.google.guava", "guava", "32.1.3-jre"),
                ),
                (
                    "META-INF/maven/com.google.guava/guava/pom.xml",
                    &pom_xml_with_deps(
                        "com.google.guava",
                        "guava",
                        "32.1.3-jre",
                        &[("com.google.guava", "failureaccess", "1.0.1")],
                    ),
                ),
            ],
        );
        let meta = walk_jar_maven_meta(&jar);
        assert_eq!(meta.len(), 1);
        assert_eq!(meta[0].coord.artifact_id, "guava");
        assert_eq!(meta[0].declared_deps.len(), 1);
        assert_eq!(meta[0].declared_deps[0].artifact_id, "failureaccess");
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_jar_attaches_sidecar_hash_when_present() {
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("guava.jar");
        write_jar(
            &jar,
            &[(
                "META-INF/maven/com.google.guava/guava/pom.properties",
                &pom_properties("com.google.guava", "guava", "32.1.3-jre"),
            )],
        );
        let hex = "b".repeat(64);
        std::fs::write(dir.path().join("guava.jar.sha256"), &hex).unwrap();

        let meta = walk_jar_maven_meta(&jar);
        assert_eq!(meta.len(), 1);
        let sidecar = meta[0]
            .sidecar_hash
            .as_ref()
            .expect("sidecar hash must be attached");
        assert_eq!(sidecar.algorithm, HashAlgorithm::Sha256);
        assert_eq!(sidecar.value.as_str(), &hex);
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_jar_no_sidecar_still_computes_archive_sha256() {
        // Even when no `.sha256`/`.sha512`/`.sha1` sidecar exists
        // alongside the JAR (the common container-image case where
        // ~/.m2 isn't present), the walker stream-hashes the JAR
        // and attaches a SHA-256. Maven sidecars are usually SHA-1
        // only; the computed SHA-256 is what lifts sbomqs
        // `comp_with_strong_checksums` out of 0/10.
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("guava.jar");
        write_jar(
            &jar,
            &[(
                "META-INF/maven/com.google.guava/guava/pom.properties",
                &pom_properties("com.google.guava", "guava", "32.1.3-jre"),
            )],
        );
        let meta = walk_jar_maven_meta(&jar);
        assert_eq!(meta.len(), 1);
        assert!(meta[0].sidecar_hash.is_none());
        let sha256 = meta[0]
            .archive_sha256
            .as_ref()
            .expect("archive SHA-256 must be computed when no sidecar is present");
        assert_eq!(sha256.algorithm, HashAlgorithm::Sha256);
        assert_eq!(sha256.value.as_str().len(), 64);
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_jar_with_sha1_sidecar_also_gets_sha256() {
        // When a SHA-1 sidecar (Maven Central default) exists, the
        // walker emits BOTH the sidecar hash AND a computed SHA-256,
        // so consumers can pick the strongest algorithm per
        // component. sbomqs grades SHA-256 as strong and SHA-1 as
        // weak; both land on `entry.hashes`.
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("guava.jar");
        write_jar(
            &jar,
            &[(
                "META-INF/maven/com.google.guava/guava/pom.properties",
                &pom_properties("com.google.guava", "guava", "32.1.3-jre"),
            )],
        );
        let sha1_hex = "a".repeat(40);
        std::fs::write(dir.path().join("guava.jar.sha1"), &sha1_hex).unwrap();
        let meta = walk_jar_maven_meta(&jar);
        assert_eq!(meta.len(), 1);
        let sidecar = meta[0].sidecar_hash.as_ref().expect("sha1 sidecar");
        assert_eq!(sidecar.algorithm, HashAlgorithm::Sha1);
        let sha256 = meta[0].archive_sha256.as_ref().expect("computed sha256");
        assert_eq!(sha256.algorithm, HashAlgorithm::Sha256);
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_fat_jar_only_primary_coord_gets_archive_sha256() {
        // Fat / shaded JARs ship META-INF/maven dirs for their
        // vendored dependencies. The archive SHA-256 describes the
        // outer JAR, not the vendored artifacts, so it attaches only
        // to the primary coord (matched by filename stem).
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("myapp-1.0.jar");
        write_jar(
            &jar,
            &[
                (
                    "META-INF/maven/com.example/myapp/pom.properties",
                    &pom_properties("com.example", "myapp", "1.0"),
                ),
                (
                    "META-INF/maven/com.google.guava/guava/pom.properties",
                    &pom_properties("com.google.guava", "guava", "32.1.3-jre"),
                ),
            ],
        );
        let meta = walk_jar_maven_meta(&jar);
        assert_eq!(meta.len(), 2);
        let primary = meta
            .iter()
            .find(|m| m.coord.artifact_id == "myapp")
            .expect("primary coord present");
        let vendored = meta
            .iter()
            .find(|m| m.coord.artifact_id == "guava")
            .expect("vendored coord present");
        assert!(primary.archive_sha256.is_some());
        assert!(vendored.archive_sha256.is_none());
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_jar_without_pom_xml_returns_empty_deps() {
        // A JAR that ships pom.properties but no pom.xml — should still
        // emit a coord entry with empty declared_deps.
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("bare.jar");
        write_jar(
            &jar,
            &[(
                "META-INF/maven/com.example/bare/pom.properties",
                &pom_properties("com.example", "bare", "1.0"),
            )],
        );
        let meta = walk_jar_maven_meta(&jar);
        assert_eq!(meta.len(), 1);
        assert!(meta[0].declared_deps.is_empty());
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_fat_jar_collects_one_meta_per_vendored_artifact() {
        // Shaded / uber JAR: multiple META-INF/maven/<g>/<a>/ directories,
        // each with its own pom.properties + pom.xml. Each yields a
        // separate EmbeddedMavenMeta.
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("uber.jar");
        write_jar(
            &jar,
            &[
                (
                    "META-INF/maven/com.example/foo/pom.properties",
                    &pom_properties("com.example", "foo", "1.0"),
                ),
                (
                    "META-INF/maven/com.example/foo/pom.xml",
                    &pom_xml_with_deps(
                        "com.example",
                        "foo",
                        "1.0",
                        &[("com.example", "bar", "2.0")],
                    ),
                ),
                (
                    "META-INF/maven/com.example/bar/pom.properties",
                    &pom_properties("com.example", "bar", "2.0"),
                ),
                (
                    "META-INF/maven/com.example/bar/pom.xml",
                    &pom_xml_with_deps("com.example", "bar", "2.0", &[]),
                ),
            ],
        );
        let meta = walk_jar_maven_meta(&jar);
        assert_eq!(meta.len(), 2);
        let foo = meta.iter().find(|m| m.coord.artifact_id == "foo").unwrap();
        let bar = meta.iter().find(|m| m.coord.artifact_id == "bar").unwrap();
        assert_eq!(foo.declared_deps.len(), 1);
        assert!(bar.declared_deps.is_empty());
    }

    #[test]
    fn jar_scan_builds_edges_from_disk_observed_coord_index() {
        // End-to-end via `read()`: three JARs on disk — foo (declares
        // bar), bar (declares baz), baz (leaf). The coord index built
        // from disk tells us which versions are actually here; the
        // emitted edges use those.
        let dir = tempfile::tempdir().unwrap();
        write_jar(
            &dir.path().join("foo-1.0.jar"),
            &[
                (
                    "META-INF/maven/ex/foo/pom.properties",
                    &pom_properties("ex", "foo", "1.0"),
                ),
                (
                    "META-INF/maven/ex/foo/pom.xml",
                    &pom_xml_with_deps("ex", "foo", "1.0", &[("ex", "bar", "2.0")]),
                ),
            ],
        );
        write_jar(
            &dir.path().join("bar-2.0.jar"),
            &[
                (
                    "META-INF/maven/ex/bar/pom.properties",
                    &pom_properties("ex", "bar", "2.0"),
                ),
                (
                    "META-INF/maven/ex/bar/pom.xml",
                    &pom_xml_with_deps("ex", "bar", "2.0", &[("ex", "baz", "3.0")]),
                ),
            ],
        );
        write_jar(
            &dir.path().join("baz-3.0.jar"),
            &[(
                "META-INF/maven/ex/baz/pom.properties",
                &pom_properties("ex", "baz", "3.0"),
            )],
        );
        let entries = read(dir.path(), false, &Default::default());
        let foo = entries.iter().find(|e| e.name == "foo").unwrap();
        assert_eq!(foo.depends, vec!["pkg:maven/ex/bar@2.0".to_string()]);
        let bar = entries.iter().find(|e| e.name == "bar").unwrap();
        assert_eq!(bar.depends, vec!["pkg:maven/ex/baz@3.0".to_string()]);
        let baz = entries.iter().find(|e| e.name == "baz").unwrap();
        assert!(baz.depends.is_empty());
        // JAR-sourced entries are analyzed-tier.
        for e in [foo, bar, baz] {
            assert_eq!(e.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Analyzed));
        }
    }

    #[test]
    fn jar_scan_drops_edges_with_no_matching_jar_on_disk() {
        // foo declares a dep on `missing`, but no JAR for `missing`
        // exists on disk. The edge is dropped — honest about what
        // we actually have.
        let dir = tempfile::tempdir().unwrap();
        write_jar(
            &dir.path().join("foo-1.0.jar"),
            &[
                (
                    "META-INF/maven/ex/foo/pom.properties",
                    &pom_properties("ex", "foo", "1.0"),
                ),
                (
                    "META-INF/maven/ex/foo/pom.xml",
                    &pom_xml_with_deps("ex", "foo", "1.0", &[("ex", "missing", "2.0")]),
                ),
            ],
        );
        let entries = read(dir.path(), false, &Default::default());
        let foo = entries.iter().find(|e| e.name == "foo").unwrap();
        // missing wasn't observed on disk — edge dropped.
        assert!(foo.depends.is_empty());
        assert!(entries.iter().all(|e| e.name != "missing"));
    }

    /// Spec 1982 (#2088): a JAR's embedded pom declaring `baz` only in a
    /// profile that is not active by default gives no edge to `baz`, though
    /// its JAR is on disk; `bar`, a plain dependency, keeps its edge.
    #[test]
    fn spec1982_jar_edges_skip_a_profile_dependency() {
        let dir = tempfile::tempdir().unwrap();
        let pom: &[u8] = br#"<project><groupId>ex</groupId><artifactId>foo</artifactId><version>1.0</version>
<dependencies><dependency><groupId>ex</groupId><artifactId>bar</artifactId><version>2.0</version></dependency></dependencies>
<profiles><profile><id>extra</id>
<dependencies><dependency><groupId>ex</groupId><artifactId>baz</artifactId><version>3.0</version></dependency></dependencies>
</profile></profiles></project>"#;
        write_jar(
            &dir.path().join("foo-1.0.jar"),
            &[("META-INF/maven/ex/foo/pom.properties", &pom_properties("ex", "foo", "1.0")[..]), ("META-INF/maven/ex/foo/pom.xml", pom)],
        );
        for (name, v) in [("bar", "2.0"), ("baz", "3.0")] {
            write_jar(
                &dir.path().join(format!("{name}-{v}.jar")),
                &[(format!("META-INF/maven/ex/{name}/pom.properties").as_str(), &pom_properties("ex", name, v)[..])],
            );
        }
        let entries = read(dir.path(), false, &Default::default());
        assert!(entries.iter().any(|e| e.name == "baz"), "the premise: baz's JAR is on disk");
        let foo = entries.iter().find(|e| e.name == "foo").unwrap();
        assert_eq!(foo.depends, vec!["pkg:maven/ex/bar@2.0".to_string()]);
    }

    #[test]
    fn jar_scan_uses_on_disk_version_even_when_pom_xml_declares_different() {
        // foo's pom.xml says "depends on bar@2.0", but the bar JAR
        // on disk is at 2.5. The edge target's identity is by
        // (group, artifact) — we resolve to whatever's actually on
        // disk, which is bar@2.5.
        let dir = tempfile::tempdir().unwrap();
        write_jar(
            &dir.path().join("foo-1.0.jar"),
            &[
                (
                    "META-INF/maven/ex/foo/pom.properties",
                    &pom_properties("ex", "foo", "1.0"),
                ),
                (
                    "META-INF/maven/ex/foo/pom.xml",
                    &pom_xml_with_deps("ex", "foo", "1.0", &[("ex", "bar", "2.0")]),
                ),
            ],
        );
        write_jar(
            &dir.path().join("bar-2.5.jar"),
            &[(
                "META-INF/maven/ex/bar/pom.properties",
                &pom_properties("ex", "bar", "2.5"),
            )],
        );
        let entries = read(dir.path(), false, &Default::default());
        let bar = entries.iter().find(|e| e.name == "bar").unwrap();
        // Version is the one on disk, not the one declared.
        assert_eq!(bar.version, "2.5");
        let foo = entries.iter().find(|e| e.name == "foo").unwrap();
        // Spec 1985 (R3): the edge names the version on disk, bar@2.5.
        assert_eq!(foo.depends, vec!["pkg:maven/ex/bar@2.5".to_string()]);
    }

    #[test]
    fn read_pom_xml_emits_source_tier() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r#"<?xml version="1.0"?>
<project>
  <groupId>com.example</groupId>
  <artifactId>app</artifactId>
  <version>1.0.0</version>
  <dependencies>
    <dependency>
      <groupId>com.google.guava</groupId>
      <artifactId>guava</artifactId>
      <version>32.1.3-jre</version>
    </dependency>
  </dependencies>
</project>"#,
        )
        .unwrap();
        let entries = read(dir.path(), false, &Default::default());
        // Pre-milestone-070: the workspace root ("app") was suppressed
        // — the project's own pom.xml coord wasn't emitted as a
        // dependency.
        // Post-milestone-070: "app" IS emitted, but as the source-tree
        // main-module per FR-001 (NOT as a dependency). The
        // C40-tag-driven `waybill:component-role: main-module`
        // annotation distinguishes it from real deps. The declared
        // dep "guava" is still emitted at source-tier.
        let app_entry = entries.iter().find(|e| e.name == "app");
        assert!(
            app_entry.is_some(),
            "post-070: project's own pom.xml emits a main-module entry; got {entries:?}"
        );
        assert_eq!(
            app_entry
                .unwrap()
                .extra_annotations
                .get("waybill:component-role")
                .and_then(|v| v.as_str()),
            Some("main-module"),
            "post-070: project-self entry MUST carry the C40 main-module tag"
        );
        assert!(entries.iter().any(|e| e.name == "guava"));
        for e in &entries {
            assert_eq!(e.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
        }
    }

    #[test]
    fn read_empty_rootfs_returns_zero() {
        let dir = tempfile::tempdir().unwrap();
        assert!(read(dir.path(), false, &Default::default()).is_empty());
    }

    // --- M2 repo cache walker --------------------------------------------

    fn write_cached_pom(
        repo_root: &Path,
        group: &str,
        artifact: &str,
        version: &str,
        body: &str,
    ) {
        let group_path = group.replace('.', "/");
        let rel = format!("{group_path}/{artifact}/{version}/{artifact}-{version}.pom");
        let full = repo_root.join(&rel);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&full, body).unwrap();
    }

    #[test]
    fn cache_read_pom_roundtrips() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "com.google.guava",
            "guava",
            "32.1.3-jre",
            r#"<?xml version="1.0"?>
<project>
  <groupId>com.google.guava</groupId>
  <artifactId>guava</artifactId>
  <version>32.1.3-jre</version>
  <dependencies>
    <dependency>
      <groupId>com.google.guava</groupId>
      <artifactId>failureaccess</artifactId>
      <version>1.0.1</version>
    </dependency>
  </dependencies>
</project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let (bytes, source) = cache
            .read_pom("com.google.guava", "guava", "32.1.3-jre")
            .expect("cached pom readable");
        assert!(std::str::from_utf8(&bytes).unwrap().contains("failureaccess"));
        assert_eq!(source, PomSource::Rootfs);
    }

    #[test]
    fn bfs_walks_three_deep_chain() {
        // cache: A(1) → B(2) → C(3) → D(4), each cached.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "a",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>a</artifactId><version>1</version>
<dependencies><dependency><groupId>ex</groupId><artifactId>b</artifactId><version>2</version></dependency></dependencies>
</project>"#,
        );
        write_cached_pom(
            &repo_root,
            "ex",
            "b",
            "2",
            r#"<project><groupId>ex</groupId><artifactId>b</artifactId><version>2</version>
<dependencies><dependency><groupId>ex</groupId><artifactId>c</artifactId><version>3</version></dependency></dependencies>
</project>"#,
        );
        write_cached_pom(
            &repo_root,
            "ex",
            "c",
            "3",
            r#"<project><groupId>ex</groupId><artifactId>c</artifactId><version>3</version>
<dependencies><dependency><groupId>ex</groupId><artifactId>d</artifactId><version>4</version></dependency></dependencies>
</project>"#,
        );
        write_cached_pom(
            &repo_root,
            "ex",
            "d",
            "4",
            r#"<project><groupId>ex</groupId><artifactId>d</artifactId><version>4</version></project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex".into(), "a".into(), "1".into())],
            None,
            true,
            "/p/pom.xml",
            None,
        );
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"a"));
        assert!(names.contains(&"b"));
        assert!(names.contains(&"c"));
        assert!(names.contains(&"d"));
        let b = entries.iter().find(|e| e.name == "b").unwrap();
        assert_eq!(b.depends, vec!["pkg:maven/ex/c@3".to_string()]);
        // Leaf node — no outbound.
        let d = entries.iter().find(|e| e.name == "d").unwrap();
        assert!(d.depends.is_empty());
        // All transitive entries tagged source_type = "transitive".
        for e in &entries {
            assert_eq!(e.source_type.as_deref(), Some("transitive"));
            assert_eq!(e.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
        }
    }

    /// Spec 1985 (R3): a walked entry names its children by package URL, at
    /// the version its POM declares, so an edge cannot land on another
    /// version that shares the artifactId.
    /// Spec 1986 (#2116, research R6): an absent imported BOM's C151 names
    /// it and why it stayed unresolved, as an absent parent's does.
    #[test]
    fn spec1986_the_absent_bom_reason_names_the_bom() {
        let bom = |a: &str, o: LookupOutcome| (("org.waybill.fixture".to_string(), a.to_string(), "2.0.0".to_string()), o);
        assert_eq!(
            missing_bom_reason(&[bom("waybill-fixture-bom", LookupOutcome::NotAsked)], false),
            "no <version> in pom.xml; managed versions from the imported BOM org.waybill.fixture:waybill-fixture-bom:2.0.0 \
             are unknown (the BOM is not in the scan root; deps.dev was not asked)"
        );
        assert_eq!(
            missing_bom_reason(
                &[bom("waybill-fixture-bom", LookupOutcome::Unknown), bom("waybill-fixture-other", LookupOutcome::Failed)],
                true
            ),
            "no <version> in pom.xml; managed versions from the imported BOMs org.waybill.fixture:waybill-fixture-bom:2.0.0, \
             org.waybill.fixture:waybill-fixture-other:2.0.0 are unknown (the BOMs are not in the scan root, nor in the \
             host's local repository; deps.dev does not know it)"
        );
    }

    #[test]
    fn spec1985_walk_edges_are_package_urls() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "a",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>a</artifactId><version>1</version>
<dependencies><dependency><groupId>ex</groupId><artifactId>b</artifactId><version>2</version></dependency></dependencies>
</project>"#,
        );
        write_cached_pom(&repo_root, "ex", "b", "2", r#"<project><groupId>ex</groupId><artifactId>b</artifactId><version>2</version></project>"#);
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let entries =
            bfs_transitive_poms(&cache, &HashMap::new(), &[("ex".into(), "a".into(), "1".into())], None, true, "/p/pom.xml", None);
        let a = entries.iter().find(|e| e.name == "a").unwrap();
        assert_eq!(a.depends, vec!["pkg:maven/ex/b@2".to_string()]);
    }

    /// Spec 1985 (R3): a package URL nothing in the reader's output emitted
    /// falls back to `group:artifact`, the name the scan-wide index resolves,
    /// as before; one that was emitted stays exact.
    #[test]
    fn spec1985_unemitted_package_urls_fall_back_to_names() {
        let mut entries = vec![
            build_transitive_entry("ex", "a", "1", vec!["pkg:maven/ex/b@2".into(), "pkg:maven/ex/c@3".into(), "d".into()], "/p", None)
                .unwrap(),
            build_transitive_entry("ex", "b", "2", Vec::new(), "/p", None).unwrap(),
        ];
        name_unemitted_depends(&mut entries);
        assert_eq!(entries[0].depends, vec!["pkg:maven/ex/b@2".to_string(), "ex:c".to_string(), "d".to_string()]);
    }

    // --- PomSource emission gate (Phase 1) ------------------------------

    #[test]
    fn bfs_emits_only_rootfs_sourced_transitives() {
        // Rootfs has alpha's POM declaring a dep on beta.
        // Host has beta's POM (no deps).
        // Seed BFS from alpha.
        // Expected: alpha emits (rootfs-sourced), beta does NOT
        // emit (host-only sourced) — matches the artifact-SBOM
        // principle that only bytes present in the scanned rootfs
        // surface as components.
        let dir = tempfile::tempdir().unwrap();
        let rootfs_repo = dir.path().join("rootfs/.m2/repository");
        let host_repo = dir.path().join("host/.m2/repository");
        write_cached_pom(
            &rootfs_repo,
            "ex.a",
            "alpha",
            "1.0",
            r#"<project><groupId>ex.a</groupId><artifactId>alpha</artifactId><version>1.0</version>
<dependencies><dependency><groupId>ex.b</groupId><artifactId>beta</artifactId><version>1.0</version></dependency></dependencies>
</project>"#,
        );
        write_cached_pom(
            &host_repo,
            "ex.b",
            "beta",
            "1.0",
            r#"<project><groupId>ex.b</groupId><artifactId>beta</artifactId><version>1.0</version></project>"#,
        );

        let cache = MavenRepoCache::for_tests_with_host(vec![rootfs_repo], vec![host_repo]);
        // Artifact scope (an image scan): only bytes in the rootfs surface.
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex.a".into(), "alpha".into(), "1.0".into())],
            None,
            false,
            "/p/pom.xml",
            None,
        );
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(
            names.contains(&"alpha"),
            "rootfs-sourced alpha must emit: {names:?}",
        );
        assert!(
            !names.contains(&"beta"),
            "host-only beta must NOT emit in artifact scope: {names:?}",
        );
        // Spec 1987 (#2121, research R5): in manifest scope, under
        // `--maven-host-repository` (the only way host roots exist), beta is
        // emitted and recorded as the host's; the walked index names both.
        let (entries, walked) = bfs_transitive_poms_walked(
            &cache,
            &HashMap::new(),
            &[("ex.a".into(), "alpha".into(), "1.0".into())],
            None,
            true,
            "/p/pom.xml",
            None,
        );
        let beta = entries.iter().find(|e| e.name == "beta").expect("host beta emits in manifest scope");
        assert_eq!(
            beta.extra_annotations["waybill:management-source"],
            serde_json::json!([{"source": "host-repository", "from": "ex/b/beta/1.0/beta-1.0.pom", "decided": ["dependencies"]}])
        );
        assert_eq!(walked["pkg:maven/ex.a/alpha@1.0"].from, PomFrom::Tree);
        assert_eq!(walked["pkg:maven/ex.a/alpha@1.0"].edges, ["pkg:maven/ex.b/beta@1.0"]);
        assert_eq!(walked["pkg:maven/ex.b/beta@1.0"].from, PomFrom::Host { pom: "ex/b/beta/1.0/beta-1.0.pom".into() });
    }

    /// Spec 1987 (FR-008, research R6): a walked list is read only when every
    /// edge reaches an emitted component.
    #[test]
    fn s1987_a_walked_list_with_a_dropped_target_is_unread() {
        let mut a = build_transitive_entry("ex.a", "alpha", "1.0", vec!["pkg:maven/ex.b/beta@1.0".into()], "/p/pom.xml", None).unwrap();
        let b = build_transitive_entry("ex.b", "beta", "1.0", Vec::new(), "/p/pom.xml", None).unwrap();
        let walked: HashSet<String> = ["pkg:maven/ex.a/alpha@1.0".to_string()].into();
        // beta emitted: alpha's list is read.
        let mut out = vec![a.clone(), b];
        mark_unread_lists(&mut out, &walked);
        assert!(waybill_catalog::entry::DependenciesUnread::of(&out[0].extra_annotations).is_none());
        // beta not emitted: alpha's list is not.
        mark_unread_lists(std::slice::from_mut(&mut a), &walked);
        assert!(waybill_catalog::entry::DependenciesUnread::of(&a.extra_annotations).is_some());
    }

    #[test]
    fn bfs_resolution_uses_host_parent_pom_but_doesnt_emit_it() {
        // Rootfs has child's POM which inherits from a parent POM
        // that's only in the host cache. The parent POM carries a
        // property definition (`ext.version = 2.0`) that the child
        // uses to pin its own dep on `ex.external:ext:${ext.version}`.
        //
        // Without the host fallback for resolution, `ext.version`
        // would fail to resolve and the child's edge on `ext` would
        // drop. With the fallback (but gated emission), resolution
        // works AND the parent coord doesn't leak as a component.
        let dir = tempfile::tempdir().unwrap();
        let rootfs_repo = dir.path().join("rootfs/.m2/repository");
        let host_repo = dir.path().join("host/.m2/repository");
        write_cached_pom(
            &rootfs_repo,
            "ex.child",
            "foo",
            "1.0",
            r#"<project>
<parent><groupId>ex.parent</groupId><artifactId>parent</artifactId><version>1.0</version></parent>
<groupId>ex.child</groupId><artifactId>foo</artifactId><version>1.0</version>
<dependencies>
  <dependency><groupId>ex.external</groupId><artifactId>ext</artifactId><version>${ext.version}</version></dependency>
</dependencies>
</project>"#,
        );
        write_cached_pom(
            &host_repo,
            "ex.parent",
            "parent",
            "1.0",
            r#"<project><groupId>ex.parent</groupId><artifactId>parent</artifactId><version>1.0</version>
<properties><ext.version>2.0</ext.version></properties>
</project>"#,
        );

        let cache = MavenRepoCache::for_tests_with_host(vec![rootfs_repo], vec![host_repo]);
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex.child".into(), "foo".into(), "1.0".into())],
            None,
            true,
            "/p/pom.xml",
            None,
        );
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        // foo is rootfs-sourced → emits.
        assert!(names.contains(&"foo"), "rootfs foo must emit: {names:?}");
        // Parent coord must NOT leak as a component — resolution-only.
        assert!(
            !names.contains(&"parent"),
            "host parent must not emit: {names:?}",
        );
        // foo's declared edge on `ext` must resolve via host parent —
        // the `depends` list carries the edge as proof the host-
        // sourced parent POM was consulted for property resolution.
        let foo = entries.iter().find(|e| e.name == "foo").unwrap();
        assert!(
            foo.depends.iter().any(|d| d.contains("/ext@")),
            "ext edge must resolve via host parent: depends = {:?}",
            foo.depends,
        );
    }

    #[test]
    fn bfs_host_only_coords_dont_leak_when_seeded_from_host() {
        // Degenerate case: rootfs empty, host populated. Nothing
        // should emit — even if we seed BFS with a coord whose POM
        // sits in the host cache (this shouldn't happen in practice
        // because `walk_rootfs_poms` is rootfs-scoped, but the gate
        // must hold regardless).
        let dir = tempfile::tempdir().unwrap();
        let host_repo = dir.path().join("host/.m2/repository");
        write_cached_pom(
            &host_repo,
            "ex.only",
            "hosted",
            "1.0",
            r#"<project><groupId>ex.only</groupId><artifactId>hosted</artifactId><version>1.0</version></project>"#,
        );

        let cache = MavenRepoCache::for_tests_with_host(Vec::new(), vec![host_repo]);
        // Artifact scope (an image scan). Spec 1987 (#2121, research R5): in
        // manifest scope, under `--maven-host-repository`, a host POM's
        // coordinate is emitted and recorded as the host's
        // (`bfs_emits_only_rootfs_sourced_transitives`).
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex.only".into(), "hosted".into(), "1.0".into())],
            None,
            false,
            "/p/pom.xml",
            None,
        );
        assert!(
            entries.is_empty(),
            "host-only coords must never emit in artifact scope, even when BFS-seeded: {entries:?}",
        );
    }

    // --- On-disk JAR gate (M1) ------------------------------------------

    #[test]
    fn bfs_pom_only_coord_without_jar_does_not_emit() {
        // Rootfs has alpha's POM cached but no JAR. Under M1's
        // artifact-presence gate, alpha must NOT emit — the POM
        // alone isn't a distributable artifact (matches the
        // parent-POM / BOM-aggregator case: cached `.pom` but no
        // accompanying `.jar`).
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex.a",
            "alpha",
            "1.0",
            r#"<project><groupId>ex.a</groupId><artifactId>alpha</artifactId><version>1.0</version></project>"#,
        );

        let cache = MavenRepoCache::for_tests(vec![repo_root]);
        // Empty on_disk_jar_coords → alpha has no JAR on disk.
        let on_disk: HashSet<(String, String, String)> = HashSet::new();
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex.a".into(), "alpha".into(), "1.0".into())],
            None,
            true,
            "/p/pom.xml",
            Some(&on_disk),
        );
        assert!(
            entries.is_empty(),
            "POM-only coord without on-disk JAR must not emit: {entries:?}",
        );
    }

    #[test]
    fn bfs_pom_plus_jar_coord_emits_transitive() {
        // Rootfs has both alpha's POM AND a matching JAR (signaled
        // via `on_disk_jar_coords`). Transitive emission fires.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex.a",
            "alpha",
            "1.0",
            r#"<project><groupId>ex.a</groupId><artifactId>alpha</artifactId><version>1.0</version></project>"#,
        );

        let cache = MavenRepoCache::for_tests(vec![repo_root]);
        let mut on_disk: HashSet<(String, String, String)> = HashSet::new();
        on_disk.insert(("ex.a".into(), "alpha".into(), "1.0".into()));
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex.a".into(), "alpha".into(), "1.0".into())],
            None,
            true,
            "/p/pom.xml",
            Some(&on_disk),
        );
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"alpha"), "POM+JAR coord must emit: {names:?}");
    }

    #[test]
    fn bfs_parent_pom_consulted_for_resolution_doesnt_emit_without_jar() {
        // Rootfs has child's POM + JAR (child emits). Parent POM is
        // ALSO in the cache (packaging=pom, no JAR) and is needed
        // for property resolution. Parent must NOT emit but its
        // properties must flow through to child's edges.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex.child",
            "foo",
            "1.0",
            r#"<project>
<parent><groupId>ex.parent</groupId><artifactId>parent</artifactId><version>1.0</version></parent>
<groupId>ex.child</groupId><artifactId>foo</artifactId><version>1.0</version>
<dependencies>
  <dependency><groupId>ex.external</groupId><artifactId>ext</artifactId><version>${ext.version}</version></dependency>
</dependencies>
</project>"#,
        );
        write_cached_pom(
            &repo_root,
            "ex.parent",
            "parent",
            "1.0",
            r#"<project><groupId>ex.parent</groupId><artifactId>parent</artifactId><version>1.0</version>
<packaging>pom</packaging>
<properties><ext.version>2.0</ext.version></properties>
</project>"#,
        );

        let cache = MavenRepoCache::for_tests(vec![repo_root]);
        // Only foo has a JAR; parent does not (it's packaging=pom).
        let mut on_disk: HashSet<(String, String, String)> = HashSet::new();
        on_disk.insert(("ex.child".into(), "foo".into(), "1.0".into()));
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex.child".into(), "foo".into(), "1.0".into())],
            None,
            true,
            "/p/pom.xml",
            Some(&on_disk),
        );
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"foo"), "foo must emit (has JAR): {names:?}");

        assert!(
            !names.contains(&"parent"),
            "parent POM must not emit (no JAR): {names:?}",
        );
        // foo's declared edge on `ext` resolves via the (non-emitted)
        // parent POM's property — the `depends` list proves parent
        // was consulted for resolution.
        let foo = entries.iter().find(|e| e.name == "foo").unwrap();
        assert!(
            foo.depends.iter().any(|d| d.contains("/ext@")),
            "ext edge must resolve via parent POM property: depends = {:?}",
            foo.depends,
        );
    }

    // --- M6: version-aware artifact-presence gate ----------------------

    #[test]
    fn bfs_wrong_version_with_matching_group_artifact_does_not_emit() {
        // JAR walk finds `maven-artifact-3.9.6.jar` on disk; BFS
        // cache resolves a parent-POM chain that references
        // `maven-artifact@3.2.5`. Pre-M6's coarser `(group, artifact)`
        // key would let 3.2.5 through (the coord family matches).
        // Post-M6 the gate requires exact version match, so 3.2.5
        // drops — it has no JAR on disk.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        // Cached POM for 3.2.5 (the wrong-version BFS target).
        write_cached_pom(
            &repo_root,
            "org.apache.maven",
            "maven-artifact",
            "3.2.5",
            r#"<project><groupId>org.apache.maven</groupId><artifactId>maven-artifact</artifactId><version>3.2.5</version></project>"#,
        );

        let cache = MavenRepoCache::for_tests(vec![repo_root]);
        // On-disk coord set represents what JAR walker found:
        // maven-artifact at version 3.9.6 only.
        let mut on_disk: HashSet<(String, String, String)> = HashSet::new();
        on_disk.insert((
            "org.apache.maven".into(),
            "maven-artifact".into(),
            "3.9.6".into(),
        ));
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[(
                "org.apache.maven".into(),
                "maven-artifact".into(),
                "3.2.5".into(),
            )],
            None,
            true,
            "/p/pom.xml",
            Some(&on_disk),
        );
        assert!(
            entries.is_empty(),
            "wrong-version coord must not emit even with matching group/artifact: {entries:?}",
        );
    }

    #[test]
    fn bfs_correct_version_still_emits() {
        // Regression guard: the on-disk version matches the BFS-
        // resolved version. Gate passes, entry emits.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "org.apache.maven",
            "maven-artifact",
            "3.9.6",
            r#"<project><groupId>org.apache.maven</groupId><artifactId>maven-artifact</artifactId><version>3.9.6</version></project>"#,
        );

        let cache = MavenRepoCache::for_tests(vec![repo_root]);
        let mut on_disk: HashSet<(String, String, String)> = HashSet::new();
        on_disk.insert((
            "org.apache.maven".into(),
            "maven-artifact".into(),
            "3.9.6".into(),
        ));
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[(
                "org.apache.maven".into(),
                "maven-artifact".into(),
                "3.9.6".into(),
            )],
            None,
            true,
            "/p/pom.xml",
            Some(&on_disk),
        );
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(
            names.contains(&"maven-artifact"),
            "exact-version match must emit: {names:?}",
        );
    }

    #[test]
    fn bfs_cycle_a_to_b_to_a_terminates() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "a",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>a</artifactId><version>1</version>
<dependencies><dependency><groupId>ex</groupId><artifactId>b</artifactId><version>1</version></dependency></dependencies>
</project>"#,
        );
        write_cached_pom(
            &repo_root,
            "ex",
            "b",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>b</artifactId><version>1</version>
<dependencies><dependency><groupId>ex</groupId><artifactId>a</artifactId><version>1</version></dependency></dependencies>
</project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex".into(), "a".into(), "1".into())],
            None,
            true,
            "/p/pom.xml",
            None,
        );
        // Each coord emitted exactly once — cycle short-circuited by
        // the seen-set on the second visit to "a".
        assert_eq!(entries.len(), 2);
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"a"));
        assert!(names.contains(&"b"));
    }

    #[test]
    fn bfs_cache_miss_stops_branch_gracefully() {
        // A cached (declares B). B not cached. Expect A with
        // depends=["B"], B with empty depends, no further entries.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "a",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>a</artifactId><version>1</version>
<dependencies><dependency><groupId>ex</groupId><artifactId>b</artifactId><version>1</version></dependency></dependencies>
</project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex".into(), "a".into(), "1".into())],
            None,
            true,
            "/p/pom.xml",
            None,
        );
        assert_eq!(entries.len(), 2);
        let a = entries.iter().find(|e| e.name == "a").unwrap();
        assert_eq!(a.depends, vec!["pkg:maven/ex/b@1".to_string()]);
        let b = entries.iter().find(|e| e.name == "b").unwrap();
        assert!(b.depends.is_empty());
    }

    #[test]
    fn bfs_test_scope_filter_prunes_transitive_tree() {
        // A → B(scope=test) → C. Without --include-dev: only A emitted.
        // With --include-dev: A, B, C all emitted.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "a",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>a</artifactId><version>1</version>
<dependencies><dependency><groupId>ex</groupId><artifactId>b</artifactId><version>1</version><scope>test</scope></dependency></dependencies>
</project>"#,
        );
        write_cached_pom(
            &repo_root,
            "ex",
            "b",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>b</artifactId><version>1</version>
<dependencies><dependency><groupId>ex</groupId><artifactId>c</artifactId><version>1</version></dependency></dependencies>
</project>"#,
        );
        write_cached_pom(
            &repo_root,
            "ex",
            "c",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>c</artifactId><version>1</version></project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        // Spec 1985 (R1): a dependency's test-scope B is never followed, so
        // the walk emits only A (it was followed when `include_dev` was set,
        // which every reader has been since milestone 052).
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex".into(), "a".into(), "1".into())],
            None,
            true,
            "/p/pom.xml",
            None,
        );
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["a"]);
        let a = entries.iter().find(|e| e.name == "a").unwrap();
        assert!(
            a.depends.is_empty(),
            "A should drop test-scope B from edges: {:?}",
            a.depends,
        );
    }

    #[test]
    fn bfs_handles_placeholder_groups_by_skipping() {
        // A's pom declares a dep with a groupId placeholder that can't
        // be resolved. A still emits (with the artifactId listed in
        // depends), but the unresolvable dep is not queued.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "a",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>a</artifactId><version>1</version>
<dependencies><dependency><groupId>${unresolved}</groupId><artifactId>x</artifactId><version>1</version></dependency></dependencies>
</project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex".into(), "a".into(), "1".into())],
            None,
            true,
            "/p/pom.xml",
            None,
        );
        assert_eq!(entries.len(), 1);
        let a = &entries[0];
        assert_eq!(a.name, "a");
        // Spec 1985 (R3): no edge. Named by its artifactId alone it reached
        // any component called `x`; a coordinate with a placeholder is never
        // looked up (spec 1981).
        assert!(a.depends.is_empty(), "{:?}", a.depends);
    }

    #[test]
    fn bfs_empty_cache_returns_seed_only_with_empty_edges() {
        let cache = MavenRepoCache::default();
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex".into(), "a".into(), "1".into())],
            None,
            true,
            "/p/pom.xml",
            None,
        );
        // Cache miss on the seed — we still emit the coord with
        // empty depends so downstream consumers see the node.
        assert_eq!(entries.len(), 1);
        assert!(entries[0].depends.is_empty());
    }

    // --- effective-POM / parent-chain walker ---------------------------

    #[test]
    fn parse_pom_captures_dependency_management() {
        let body = r#"<?xml version="1.0"?>
<project>
  <groupId>g</groupId><artifactId>a</artifactId><version>1</version>
  <dependencyManagement>
    <dependencies>
      <dependency>
        <groupId>ex</groupId><artifactId>bar</artifactId><version>2.0</version>
      </dependency>
    </dependencies>
  </dependencyManagement>
  <dependencies>
    <dependency>
      <groupId>ex</groupId><artifactId>bar</artifactId>
    </dependency>
  </dependencies>
</project>"#;
        let doc = parse_pom_xml(body.as_bytes());
        // The managed entry lives on dependency_management, NOT dependencies.
        assert_eq!(doc.dependency_management.len(), 1);
        assert_eq!(doc.dependency_management[0].artifact_id, "bar");
        assert_eq!(doc.dependency_management[0].version.as_deref(), Some("2.0"));
        // The <dependencies> entry has no inline version.
        assert_eq!(doc.dependencies.len(), 1);
        assert!(doc.dependencies[0].version.is_none());
    }

    #[test]
    fn effective_pom_merges_parent_properties() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "parent",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version>
<properties><foo>parent</foo><bar>parent</bar></properties>
</project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let child = parse_pom_xml(
            br#"<project>
<parent><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version></parent>
<groupId>ex</groupId><artifactId>child</artifactId><version>1</version>
<properties><foo>child</foo></properties>
</project>"#,
        );
        let mut seen = HashSet::new();
        let mut memo = HashMap::new();
        let eff = build_effective_pom(child, &cache, &HashMap::new(), &mut seen, &mut memo);
        // Child wins on `foo`; `bar` inherits from parent.
        assert_eq!(eff.properties.get("foo").map(String::as_str), Some("child"));
        assert_eq!(eff.properties.get("bar").map(String::as_str), Some("parent"));
    }

    #[test]
    fn effective_pom_merges_parent_dependency_management() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "parent",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version>
<dependencyManagement><dependencies>
  <dependency><groupId>ex</groupId><artifactId>bar</artifactId><version>2.0</version></dependency>
</dependencies></dependencyManagement>
</project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let child = parse_pom_xml(
            br#"<project>
<parent><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version></parent>
<groupId>ex</groupId><artifactId>child</artifactId><version>1</version>
</project>"#,
        );
        let mut seen = HashSet::new();
        let mut memo = HashMap::new();
        let eff = build_effective_pom(child, &cache, &HashMap::new(), &mut seen, &mut memo);
        assert_eq!(
            eff.dependency_management
                .get(&("ex".to_string(), "bar".to_string()))
                .map(String::as_str),
            Some("2.0"),
        );
    }

    #[test]
    fn grandparent_property_resolves_through_chain() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "grand",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>grand</artifactId><version>1</version>
<properties><foo>grand</foo></properties>
</project>"#,
        );
        write_cached_pom(
            &repo_root,
            "ex",
            "parent",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version>
<parent><groupId>ex</groupId><artifactId>grand</artifactId><version>1</version></parent>
</project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let child = parse_pom_xml(
            br#"<project>
<parent><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version></parent>
<groupId>ex</groupId><artifactId>child</artifactId><version>1</version>
</project>"#,
        );
        let mut seen = HashSet::new();
        let mut memo = HashMap::new();
        let eff = build_effective_pom(child, &cache, &HashMap::new(), &mut seen, &mut memo);
        assert_eq!(eff.properties.get("foo").map(String::as_str), Some("grand"));
    }

    /// Spec 1982 (#2087, R1): a parent that omits its `<groupId>` is stored
    /// under the coordinates it inherits, so its children reach the managed
    /// versions above it. Where the chain stops, `missing_parent` says where.
    #[test]
    fn spec1982_a_parent_that_omits_its_group_is_found_by_its_effective_coordinates() {
        let root: &[u8] = br#"<project><groupId>ex</groupId><artifactId>root</artifactId><version>1</version>
<dependencyManagement><dependencies>
  <dependency><groupId>ex</groupId><artifactId>x</artifactId><version>1.0</version></dependency>
</dependencies></dependencyManagement></project>"#;
        let mid: &[u8] = br#"<project><parent><groupId>ex</groupId><artifactId>root</artifactId><version>1</version></parent>
<artifactId>mid</artifactId><packaging>pom</packaging></project>"#;
        let leaf = parse_pom_xml(
            br#"<project><parent><groupId>ex</groupId><artifactId>mid</artifactId><version>1</version></parent>
<artifactId>leaf</artifactId>
<dependencies><dependency><groupId>ex</groupId><artifactId>x</artifactId></dependency></dependencies></project>"#,
        );
        assert_eq!(parse_pom_xml(mid).self_coord, None, "the premise: mid has no own coordinates");
        assert_eq!(in_tree_store_key(&parse_pom_xml(mid)).as_deref(), Some("ex:mid:1"));

        let cache = MavenRepoCache::for_tests(vec![]);
        let mut store: PomStore = HashMap::new();
        for bytes in [root, mid] {
            store.insert(in_tree_store_key(&parse_pom_xml(bytes)).unwrap(), bytes.to_vec());
        }
        let eff = build_effective_pom(leaf.clone(), &cache, &store, &mut HashSet::new(), &mut HashMap::new());
        assert_eq!(resolve_dep_version(&eff.doc.dependencies[0], &eff), Some("1.0".to_string()));
        assert_eq!(eff.missing_parent, None);

        store.remove("ex:root:1");
        let eff = build_effective_pom(leaf, &cache, &store, &mut HashSet::new(), &mut HashMap::new());
        assert_eq!(resolve_dep_version(&eff.doc.dependencies[0], &eff), None);
        assert_eq!(eff.missing_parent, Some(("ex".to_string(), "root".to_string(), "1".to_string())));
    }

    /// Spec 1982 (#2088, R4): only the project's own `<dependencies>`, and an
    /// active-by-default profile's, are its dependencies. Plugin dependencies
    /// are dropped; another profile's are kept with its id, and its managed
    /// entries and properties do not apply.
    #[test]
    fn spec1982_parse_pom_keeps_only_the_projects_dependencies() {
        let doc = parse_pom_xml(
            br#"<project><groupId>ex</groupId><artifactId>app</artifactId><version>1</version>
<properties><v>1.0</v><w>1.0</w></properties>
<dependencies><dependency><groupId>ex</groupId><artifactId>runtime</artifactId><version>1</version></dependency></dependencies>
<build>
  <pluginManagement><plugins><plugin><groupId>ex</groupId><artifactId>pm</artifactId>
    <dependencies><dependency><groupId>ex</groupId><artifactId>pm-dep</artifactId><version>1</version></dependency></dependencies>
  </plugin></plugins></pluginManagement>
  <plugins><plugin><groupId>ex</groupId><artifactId>p</artifactId>
    <dependencies><dependency><groupId>ex</groupId><artifactId>p-dep</artifactId><version>1</version></dependency></dependencies>
  </plugin></plugins>
</build>
<profiles>
  <profile><id>on</id><activation><activeByDefault>true</activeByDefault></activation>
    <properties><v>2.0</v></properties>
    <dependencyManagement><dependencies>
      <dependency><groupId>ex</groupId><artifactId>m-on</artifactId><version>2</version></dependency>
    </dependencies></dependencyManagement>
    <dependencies><dependency><groupId>ex</groupId><artifactId>on-dep</artifactId><version>1</version></dependency></dependencies>
  </profile>
  <profile><id>off</id>
    <properties><w>9.0</w></properties>
    <dependencyManagement><dependencies>
      <dependency><groupId>ex</groupId><artifactId>m-off</artifactId><version>9</version></dependency>
    </dependencies></dependencyManagement>
    <dependencies><dependency><groupId>ex</groupId><artifactId>off-dep</artifactId><version>1</version></dependency></dependencies>
    <build><plugins><plugin><groupId>ex</groupId><artifactId>pp</artifactId>
      <dependencies><dependency><groupId>ex</groupId><artifactId>pp-dep</artifactId><version>1</version></dependency></dependencies>
    </plugin></plugins></build>
  </profile>
</profiles></project>"#,
        );
        let mut deps: Vec<(&str, Option<&str>)> =
            doc.dependencies.iter().map(|d| (d.artifact_id.as_str(), d.profile.as_deref())).collect();
        deps.sort_unstable();
        assert_eq!(deps, [("off-dep", Some("off")), ("on-dep", None), ("runtime", None)]);
        let managed: Vec<&str> = doc.dependency_management.iter().map(|d| d.artifact_id.as_str()).collect();
        assert_eq!(managed, ["m-on"]);
        assert_eq!(doc.properties.get("v").map(String::as_str), Some("2.0"), "an active profile's property wins");
        assert_eq!(doc.properties.get("w").map(String::as_str), Some("1.0"), "an inactive profile's does not apply");
    }

    /// Spec 1982 (#2088, R4): the transitive walk does not follow an upstream
    /// POM's dependency on a profile that is not active by default.
    #[test]
    fn spec1982_bfs_skips_an_upstream_profile_dependency() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "a",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>a</artifactId><version>1</version>
<dependencies><dependency><groupId>ex</groupId><artifactId>b</artifactId><version>1</version></dependency></dependencies>
<profiles><profile><id>extra</id>
<dependencies><dependency><groupId>ex</groupId><artifactId>c</artifactId><version>1</version></dependency></dependencies>
</profile></profiles>
</project>"#,
        );
        for name in ["b", "c"] {
            write_cached_pom(
                &repo_root,
                "ex",
                name,
                "1",
                &format!("<project><groupId>ex</groupId><artifactId>{name}</artifactId><version>1</version></project>"),
            );
        }
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("ex".into(), "a".into(), "1".into())],
            None,
            true,
            "/p/pom.xml",
            None,
        );
        let mut names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["a", "b"]);
        let a = entries.iter().find(|e| e.name == "a").unwrap();
        assert!(!a.depends.is_empty(), "the premise: a's edge to b is kept");
        assert!(a.depends.iter().all(|d| !d.split(['/', ':', '@']).any(|part| part == "c")), "a's edges: {:?}", a.depends);
    }

    /// Spec 1982 (#2095, R2): the effective POM keeps each managed entry's
    /// scope, by the rules it already follows for versions.
    #[test]
    fn spec1982_managed_scopes_follow_the_chain_and_boms() {
        let parent: &[u8] = br#"<project><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version>
<dependencyManagement><dependencies>
  <dependency><groupId>ex</groupId><artifactId>a</artifactId><version>1</version><scope>test</scope></dependency>
  <dependency><groupId>ex</groupId><artifactId>b</artifactId><version>1</version><scope>test</scope></dependency>
  <dependency><groupId>ex</groupId><artifactId>bom</artifactId><version>1</version><type>pom</type><scope>import</scope></dependency>
</dependencies></dependencyManagement></project>"#;
        let bom: &[u8] = br#"<project><groupId>ex</groupId><artifactId>bom</artifactId><version>1</version><packaging>pom</packaging>
<dependencyManagement><dependencies>
  <dependency><groupId>ex</groupId><artifactId>c</artifactId><version>1</version><scope>provided</scope></dependency>
</dependencies></dependencyManagement></project>"#;
        let child = parse_pom_xml(
            br#"<project><parent><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version></parent>
<artifactId>child</artifactId>
<dependencyManagement><dependencies>
  <dependency><groupId>ex</groupId><artifactId>a</artifactId><scope>runtime</scope></dependency>
  <dependency><groupId>ex</groupId><artifactId>d</artifactId><scope>test</scope></dependency>
</dependencies></dependencyManagement></project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![]);
        let store: PomStore =
            [("ex:parent:1", parent), ("ex:bom:1", bom)].into_iter().map(|(k, v)| (k.to_string(), v.to_vec())).collect();
        let eff = build_effective_pom(child, &cache, &store, &mut HashSet::new(), &mut HashMap::new());
        let scope = |a: &str| eff.managed_scopes.get(&("ex".to_string(), a.to_string())).map(String::as_str);
        assert_eq!(scope("a"), Some("runtime"), "the child's managed scope beats its parent's");
        assert_eq!(scope("b"), Some("test"), "inherited from the parent");
        assert_eq!(scope("c"), Some("provided"), "from a BOM the parent imports");
        assert_eq!(scope("d"), Some("test"), "a managed entry with no version keeps its scope");
        assert_eq!(scope("bom"), None, "an import is not a dependency's scope");
        assert_eq!(
            eff.dependency_management.get(&("ex".to_string(), "a".to_string())).map(String::as_str),
            Some("1"),
            "a scope-only managed entry leaves the inherited version alone"
        );
    }

    #[test]
    fn resolve_dep_version_uses_depmgmt_when_version_absent() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "parent",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version>
<dependencyManagement><dependencies>
  <dependency><groupId>ex</groupId><artifactId>bar</artifactId><version>3.3</version></dependency>
</dependencies></dependencyManagement>
</project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let child = parse_pom_xml(
            br#"<project>
<parent><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version></parent>
<groupId>ex</groupId><artifactId>child</artifactId><version>1</version>
<dependencies>
  <dependency><groupId>ex</groupId><artifactId>bar</artifactId></dependency>
</dependencies>
</project>"#,
        );
        let mut seen = HashSet::new();
        let mut memo = HashMap::new();
        let eff = build_effective_pom(child, &cache, &HashMap::new(), &mut seen, &mut memo);
        let dep = &eff.doc.dependencies[0];
        assert_eq!(
            resolve_dep_version(dep, &eff),
            Some("3.3".to_string()),
            "version-less dep should resolve via parent's dependencyManagement",
        );
    }

    #[test]
    fn resolve_dep_version_applies_properties_to_managed_version() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        // Parent provides both the property and the dep-mgmt entry.
        write_cached_pom(
            &repo_root,
            "ex",
            "parent",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version>
<properties><bar.version>4.2</bar.version></properties>
<dependencyManagement><dependencies>
  <dependency><groupId>ex</groupId><artifactId>bar</artifactId><version>${bar.version}</version></dependency>
</dependencies></dependencyManagement>
</project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let child = parse_pom_xml(
            br#"<project>
<parent><groupId>ex</groupId><artifactId>parent</artifactId><version>1</version></parent>
<groupId>ex</groupId><artifactId>child</artifactId><version>1</version>
<dependencies>
  <dependency><groupId>ex</groupId><artifactId>bar</artifactId></dependency>
</dependencies>
</project>"#,
        );
        let mut seen = HashSet::new();
        let mut memo = HashMap::new();
        let eff = build_effective_pom(child, &cache, &HashMap::new(), &mut seen, &mut memo);
        let dep = &eff.doc.dependencies[0];
        assert_eq!(resolve_dep_version(dep, &eff), Some("4.2".to_string()));
    }

    #[test]
    fn parent_chain_cycle_guard_terminates() {
        // A's parent is B, B's parent is A. Pathological; should not
        // overflow the stack.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "a",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>a</artifactId><version>1</version>
<parent><groupId>ex</groupId><artifactId>b</artifactId><version>1</version></parent>
</project>"#,
        );
        write_cached_pom(
            &repo_root,
            "ex",
            "b",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>b</artifactId><version>1</version>
<parent><groupId>ex</groupId><artifactId>a</artifactId><version>1</version></parent>
</project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let doc = parse_pom_xml(
            br#"<project><groupId>ex</groupId><artifactId>a</artifactId><version>1</version>
<parent><groupId>ex</groupId><artifactId>b</artifactId><version>1</version></parent>
</project>"#,
        );
        let mut seen = HashSet::new();
        let mut memo = HashMap::new();
        // Should terminate, not panic/stack-overflow.
        let _eff = build_effective_pom(doc, &cache, &HashMap::new(), &mut seen, &mut memo);
    }

    #[test]
    fn parent_not_in_cache_does_not_crash() {
        let cache = MavenRepoCache::default();
        let doc = parse_pom_xml(
            br#"<project>
<parent><groupId>ex</groupId><artifactId>missing</artifactId><version>1</version></parent>
<groupId>ex</groupId><artifactId>child</artifactId><version>1</version>
<properties><foo>child</foo></properties>
</project>"#,
        );
        let mut seen = HashSet::new();
        let mut memo = HashMap::new();
        let eff = build_effective_pom(doc, &cache, &HashMap::new(), &mut seen, &mut memo);
        // Child's own properties still present; no panic from missing parent.
        assert_eq!(eff.properties.get("foo").map(String::as_str), Some("child"));
    }

    #[test]
    fn bom_import_flattens_into_dependency_management() {
        // BOM import: child's <dependencyManagement> has an entry with
        // <type>pom</type><scope>import</scope>; the imported BOM
        // contributes its own dep-mgmt entries to the effective POM.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "ex",
            "bom",
            "1",
            r#"<project><groupId>ex</groupId><artifactId>bom</artifactId><version>1</version>
<dependencyManagement><dependencies>
  <dependency><groupId>ex</groupId><artifactId>jackson-core</artifactId><version>2.17.2</version></dependency>
</dependencies></dependencyManagement>
</project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let child = parse_pom_xml(
            br#"<project>
<groupId>ex</groupId><artifactId>child</artifactId><version>1</version>
<dependencyManagement><dependencies>
  <dependency>
    <groupId>ex</groupId><artifactId>bom</artifactId><version>1</version>
    <type>pom</type><scope>import</scope>
  </dependency>
</dependencies></dependencyManagement>
</project>"#,
        );
        let mut seen = HashSet::new();
        let mut memo = HashMap::new();
        let eff = build_effective_pom(child, &cache, &HashMap::new(), &mut seen, &mut memo);
        assert_eq!(
            eff.dependency_management
                .get(&("ex".to_string(), "jackson-core".to_string()))
                .map(String::as_str),
            Some("2.17.2"),
        );
    }

    #[test]
    fn bfs_guava_like_scenario_resolves_all_deps_via_parent_chain() {
        // Simulate guava's layout: guava's pom references several deps
        // with no inline version; guava-parent's depMgmt carries those
        // versions. BFS from guava should emit every transitive coord.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().join(".m2/repository");
        write_cached_pom(
            &repo_root,
            "com.google.guava",
            "guava-parent",
            "32.1.3-jre",
            r#"<project><groupId>com.google.guava</groupId><artifactId>guava-parent</artifactId><version>32.1.3-jre</version>
<dependencyManagement><dependencies>
  <dependency><groupId>com.google.code.findbugs</groupId><artifactId>jsr305</artifactId><version>3.0.2</version></dependency>
  <dependency><groupId>org.checkerframework</groupId><artifactId>checker-qual</artifactId><version>3.37.0</version></dependency>
  <dependency><groupId>com.google.errorprone</groupId><artifactId>error_prone_annotations</artifactId><version>2.21.1</version></dependency>
  <dependency><groupId>com.google.j2objc</groupId><artifactId>j2objc-annotations</artifactId><version>2.8</version></dependency>
</dependencies></dependencyManagement>
</project>"#,
        );
        write_cached_pom(
            &repo_root,
            "com.google.guava",
            "guava",
            "32.1.3-jre",
            r#"<project>
<parent><groupId>com.google.guava</groupId><artifactId>guava-parent</artifactId><version>32.1.3-jre</version></parent>
<groupId>com.google.guava</groupId><artifactId>guava</artifactId><version>32.1.3-jre</version>
<dependencies>
  <dependency><groupId>com.google.guava</groupId><artifactId>failureaccess</artifactId><version>1.0.1</version></dependency>
  <dependency><groupId>com.google.guava</groupId><artifactId>listenablefuture</artifactId><version>9999.0-empty-to-avoid-conflict-with-guava</version></dependency>
  <dependency><groupId>com.google.code.findbugs</groupId><artifactId>jsr305</artifactId></dependency>
  <dependency><groupId>org.checkerframework</groupId><artifactId>checker-qual</artifactId></dependency>
  <dependency><groupId>com.google.errorprone</groupId><artifactId>error_prone_annotations</artifactId></dependency>
  <dependency><groupId>com.google.j2objc</groupId><artifactId>j2objc-annotations</artifactId></dependency>
</dependencies>
</project>"#,
        );
        // Emit leaf poms for each transitive so BFS can emit them as
        // components (cache miss would work too, but hitting gives a
        // closer trivy parity).
        for (g, a, v) in [
            ("com.google.guava", "failureaccess", "1.0.1"),
            (
                "com.google.guava",
                "listenablefuture",
                "9999.0-empty-to-avoid-conflict-with-guava",
            ),
            ("com.google.code.findbugs", "jsr305", "3.0.2"),
            ("org.checkerframework", "checker-qual", "3.37.0"),
            ("com.google.errorprone", "error_prone_annotations", "2.21.1"),
            ("com.google.j2objc", "j2objc-annotations", "2.8"),
        ] {
            write_cached_pom(
                &repo_root,
                g,
                a,
                v,
                &format!("<project><groupId>{g}</groupId><artifactId>{a}</artifactId><version>{v}</version></project>"),
            );
        }
        let cache = MavenRepoCache::for_tests(vec![repo_root.clone()]);
        let entries = bfs_transitive_poms(
            &cache,
            &HashMap::new(),
            &[("com.google.guava".into(), "guava".into(), "32.1.3-jre".into())],
            None,
            true,
            "/p/pom.xml",
            None,
        );
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        for expected in [
            "guava",
            "failureaccess",
            "listenablefuture",
            "jsr305",
            "checker-qual",
            "error_prone_annotations",
            "j2objc-annotations",
        ] {
            assert!(
                names.contains(&expected),
                "expected {expected} in BFS output, got {names:?}",
            );
        }
    }

    #[test]
    fn placeholder_dependency_version_becomes_design_tier() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r#"<?xml version="1.0"?>
<project>
  <groupId>g</groupId>
  <artifactId>a</artifactId>
  <version>1.0.0</version>
  <dependencies>
    <dependency>
      <groupId>com.example</groupId>
      <artifactId>sibling</artifactId>
      <version>${unresolved.version}</version>
    </dependency>
  </dependencies>
</project>"#,
        )
        .unwrap();
        let entries = read(dir.path(), false, &Default::default());
        let sibling = entries.iter().find(|e| e.name == "sibling").unwrap();
        assert_eq!(sibling.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design));
        assert_eq!(
            sibling.requirement_ranges.as_slice(),
            &["${unresolved.version}".to_string()],
        );
    }

    #[test]
    fn m236_maven_design_tier_carries_unresolved_reason() {
        // Milestone 236 (C151): every design-tier component MUST carry
        // `waybill:unresolved-reason` naming maven's specific
        // resolution boundary.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r#"<?xml version="1.0"?>
<project>
  <groupId>com.example.waybillfixture</groupId>
  <artifactId>root</artifactId>
  <version>1.0.0</version>
  <dependencies>
    <dependency>
      <groupId>com.example.waybillfixture</groupId>
      <artifactId>sibling</artifactId>
      <version>${unresolved.version}</version>
    </dependency>
  </dependencies>
</project>"#,
        )
        .unwrap();
        let entries = read(dir.path(), false, &Default::default());
        let sibling = entries.iter().find(|e| e.name == "sibling").unwrap();
        assert_eq!(sibling.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design));
        let reason = sibling
            .extra_annotations
            .get("waybill:unresolved-reason")
            .expect("C151 annotation present on design-tier maven component");
        assert_eq!(
            reason.as_str().unwrap(),
            "no <version> in pom.xml; no dependency-reduced-pom.xml or effective-pom fallback",
        );
    }

    // Milestone 100: `#[cfg(unix)]` — exercises Maven + RPM co-ownership
    // (Fedora `/usr/share/java` layout). RPM is Linux-only, so the
    // `co_owned_by=rpm` annotation assertion doesn't fire on Windows.
    #[cfg(unix)]
    #[test]
    fn read_with_claims_emits_claimed_jars_with_co_ownership_tag() {
        // Simulate Fedora's `dnf install maven` layout: a JAR in
        // /usr/share/java is owned by an RPM package, so its path is
        // in the claim set. The Maven JAR walker still extracts its
        // embedded pom.properties (dual-identity: the same bytes are
        // both `pkg:rpm/...` and `pkg:maven/...`), tagging the
        // emitted entry with `co_owned_by = Some("rpm")`.
        let dir = tempfile::tempdir().unwrap();
        let share_java = dir.path().join("usr/share/java");
        std::fs::create_dir_all(&share_java).unwrap();
        let jar_path = share_java.join("commons-io.jar");
        write_jar(
            &jar_path,
            &[(
                "META-INF/maven/commons-io/commons-io/pom.properties",
                b"groupId=commons-io\nartifactId=commons-io\nversion=2.12.0\n",
            )],
        );

        // Without the claim, the walker emits the JAR with no
        // co-ownership tag (standalone Maven artifact).
        let empty_claims: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        #[cfg(unix)]
        let empty_inodes: std::collections::HashSet<(u64, u64)> =
            std::collections::HashSet::new();
        let (no_claim, _) = read_with_claims(
            dir.path(),
            false,
            true,
            &empty_claims,
            #[cfg(unix)]
            &empty_inodes,
            None,
            &Default::default(),
        );
        assert_eq!(no_claim.len(), 1, "baseline: expected 1 Maven entry");
        assert_eq!(no_claim[0].name, "commons-io");
        assert_eq!(
            no_claim[0].co_owned_by, None,
            "standalone JAR must not carry co-ownership tag",
        );

        // With the JAR path claimed, the walker still emits but tags
        // `co_owned_by = Some("rpm")` (derived from /usr/share/java/
        // path heuristic).
        let mut claimed: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        claimed.insert(jar_path.clone());
        #[cfg(unix)]
        let claimed_inodes: std::collections::HashSet<(u64, u64)> =
            std::collections::HashSet::new();
        let (with_claim, _) = read_with_claims(
            dir.path(),
            false,
            true,
            &claimed,
            #[cfg(unix)]
            &claimed_inodes,
            None,
            &Default::default(),
        );
        assert_eq!(
            with_claim.len(),
            1,
            "claimed JAR must still emit (dual-identity); got {with_claim:?}",
        );
        assert_eq!(with_claim[0].name, "commons-io");
        assert_eq!(
            with_claim[0].co_owned_by.as_deref(),
            Some("rpm"),
            "claimed JAR under /usr/share/java must carry co_owned_by=rpm",
        );
        // archive_sha256 must be dropped on co-owned coords (the
        // RPM component owns the archive identity).
        let has_sha256 = with_claim[0].hashes.iter().any(|h| {
            matches!(
                h.algorithm,
                waybill_common::types::hash::HashAlgorithm::Sha256
            )
        });
        assert!(
            !has_sha256,
            "co-owned coord must not carry archive_sha256; hashes = {:?}",
            with_claim[0].hashes,
        );
    }

    // Milestone 100: `#[cfg(unix)]` — same RPM co-ownership coupling
    // as `read_with_claims_emits_claimed_jars_with_co_ownership_tag`.
    #[cfg(unix)]
    #[test]
    fn read_with_claims_placeholder_version_filtered_even_when_claimed() {
        // A JAR with two embedded pom.properties: one with a concrete
        // version (emits) and one with `${project.version}` (must be
        // filtered upstream in parse_pom_properties, regardless of
        // claim status). Even when the JAR path is claimed — i.e.
        // when the pre-fix claim-skip would have hidden everything —
        // placeholder entries stay hidden via the parse-level filter.
        let dir = tempfile::tempdir().unwrap();
        let share_java = dir.path().join("usr/share/java");
        std::fs::create_dir_all(&share_java).unwrap();
        let jar_path = share_java.join("multi.jar");
        write_jar(
            &jar_path,
            &[
                (
                    "META-INF/maven/com.google.guava/guava/pom.properties",
                    b"groupId=com.google.guava\nartifactId=guava\nversion=32.1.3-jre\n",
                ),
                (
                    "META-INF/maven/ex.placeholder/broken/pom.properties",
                    b"groupId=ex.placeholder\nartifactId=broken\nversion=${project.version}\n",
                ),
            ],
        );

        let mut claimed: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        claimed.insert(jar_path.clone());
        #[cfg(unix)]
        let claimed_inodes: std::collections::HashSet<(u64, u64)> =
            std::collections::HashSet::new();
        let (out, _scan_target) = read_with_claims(
            dir.path(),
            false,
            true,
            &claimed,
            #[cfg(unix)]
            &claimed_inodes,
            None,
            &Default::default(),
        );
        let names: Vec<&str> = out.iter().map(|e| e.name.as_str()).collect();
        assert!(
            names.contains(&"guava"),
            "concrete-version coord must emit: {names:?}",
        );
        assert!(
            !names.contains(&"broken"),
            "placeholder-version coord must be filtered: {names:?}",
        );
        // The emitted guava carries the co-ownership tag.
        let guava = out.iter().find(|e| e.name == "guava").unwrap();
        assert_eq!(guava.co_owned_by.as_deref(), Some("rpm"));
    }

    // --- Dual-SBOM gate (artifact vs manifest scope) --------------------

    fn write_project_pom(dir: &Path, body: &str) {
        std::fs::write(dir.join("pom.xml"), body).unwrap();
    }

    #[test]
    fn pom_xml_with_no_jars_drops_declared_deps_in_artifact_scope() {
        // Project pom.xml declaring two deps. No JARs on disk, no .m2
        // cache. Artifact scope (include_declared_deps=false) must emit
        // zero Maven components — these deps don't have bytes on disk.
        //
        // Synthetic group IDs (`ex.only`) so the host's real `.m2/`
        // can't accidentally satisfy the BFS lookup and leak coords.
        let dir = tempfile::tempdir().unwrap();
        write_project_pom(
            dir.path(),
            r#"<project>
              <groupId>ex.app</groupId><artifactId>app</artifactId><version>1.0.0</version>
              <dependencies>
                <dependency><groupId>ex.only</groupId><artifactId>alpha</artifactId><version>1.0</version></dependency>
                <dependency><groupId>ex.only</groupId><artifactId>beta</artifactId><version>2.0</version></dependency>
              </dependencies>
            </project>"#,
        );
        let claimed = std::collections::HashSet::new();
        #[cfg(unix)]
        let claimed_inodes = std::collections::HashSet::new();
        let (out, _) = read_with_claims(
            dir.path(),
            false,
            false,
            &claimed,
            #[cfg(unix)]
            &claimed_inodes,
            None,
            &Default::default(),
        );
        // Pre-milestone-070 expected `out.len() == 0` because the
        // declared deps' bytes weren't on disk and the project itself
        // wasn't emitted. Post-070 the project's pom.xml emits one
        // main-module component for `ex.app:app:1.0.0` per FR-001;
        // the declared deps still drop in artifact scope (no bytes
        // on disk). Updated to expect the single main-module entry
        // and verify the declared deps are NOT emitted.
        assert_eq!(
            out.len(),
            1,
            "post-070: artifact scope with no JARs emits exactly the project's main-module (no declared deps); got {out:?}",
        );
        assert_eq!(out[0].name, "app");
        assert_eq!(out[0].purl.as_str(), "pkg:maven/ex.app/app@1.0.0");
        assert_eq!(
            out[0]
                .extra_annotations
                .get("waybill:component-role")
                .and_then(|v| v.as_str()),
            Some("main-module"),
        );
    }

    #[test]
    fn pom_xml_with_no_jars_emits_declared_deps_in_manifest_scope() {
        // Same fixture; manifest scope (include_declared_deps=true)
        // emits both declared deps. Matches the pre-dual-SBOM
        // behavior and source-tree expectations.
        let dir = tempfile::tempdir().unwrap();
        write_project_pom(
            dir.path(),
            r#"<project>
              <groupId>ex.app</groupId><artifactId>app</artifactId><version>1.0.0</version>
              <dependencies>
                <dependency><groupId>ex.only</groupId><artifactId>alpha</artifactId><version>1.0</version></dependency>
                <dependency><groupId>ex.only</groupId><artifactId>beta</artifactId><version>2.0</version></dependency>
              </dependencies>
            </project>"#,
        );
        let claimed = std::collections::HashSet::new();
        #[cfg(unix)]
        let claimed_inodes = std::collections::HashSet::new();
        let (out, _) = read_with_claims(
            dir.path(),
            false,
            true,
            &claimed,
            #[cfg(unix)]
            &claimed_inodes,
            None,
            &Default::default(),
        );
        let names: Vec<&str> = out.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"alpha"), "alpha missing: {names:?}");
        assert!(names.contains(&"beta"), "beta missing: {names:?}");
    }

    #[test]
    fn pom_xml_with_one_cached_pom_emits_only_on_disk_coord_in_artifact_scope() {
        // Project pom.xml declaring two deps. Only alpha's .pom is
        // present in the in-rootfs .m2 cache. Artifact scope emits
        // only alpha (beta is declared-but-not-on-disk → gated out).
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        std::fs::create_dir_all(&project).unwrap();
        write_project_pom(
            &project,
            r#"<project>
              <groupId>ex.app</groupId><artifactId>app</artifactId><version>1.0.0</version>
              <dependencies>
                <dependency><groupId>ex.only</groupId><artifactId>alpha</artifactId><version>1.0</version></dependency>
                <dependency><groupId>ex.only</groupId><artifactId>beta</artifactId><version>2.0</version></dependency>
              </dependencies>
            </project>"#,
        );
        // Seed the in-rootfs .m2 cache with just alpha's POM.
        let repo_root = dir.path().join("root/.m2/repository");
        write_cached_pom(
            &repo_root,
            "ex.only",
            "alpha",
            "1.0",
            r#"<project><groupId>ex.only</groupId><artifactId>alpha</artifactId><version>1.0</version></project>"#,
        );
        let claimed = std::collections::HashSet::new();
        #[cfg(unix)]
        let claimed_inodes = std::collections::HashSet::new();
        let (out, _) = read_with_claims(
            dir.path(),
            false,
            false,
            &claimed,
            #[cfg(unix)]
            &claimed_inodes,
            None,
            &Default::default(),
        );
        let names: Vec<&str> = out.iter().map(|e| e.name.as_str()).collect();
        assert!(
            names.contains(&"alpha"),
            "cached alpha must emit in artifact scope: {names:?}",
        );
        assert!(
            !names.contains(&"beta"),
            "uncached beta must be dropped in artifact scope: {names:?}",
        );
    }

    // --- Scan-target filter (Fix B) -------------------------------------

    #[test]
    fn scan_target_primary_coord_skipped_when_artifactid_matches() {
        // A fat-jar named `myapp.jar` with primary coord
        // `com.example:myapp:1.0.0` plus two vendored non-primary
        // children. Pass `scan_target_name = Some("myapp")`. The
        // primary coord IS the SBOM subject — must be suppressed from
        // components[]. Vendored children still emit.
        let dir = tempfile::tempdir().unwrap();
        let jar_path = dir.path().join("myapp.jar");
        write_jar(
            &jar_path,
            &[
                (
                    "META-INF/maven/com.example/myapp/pom.properties",
                    b"groupId=com.example\nartifactId=myapp\nversion=1.0.0\n",
                ),
                (
                    "META-INF/maven/com.google.guava/guava/pom.properties",
                    b"groupId=com.google.guava\nartifactId=guava\nversion=32.1.3-jre\n",
                ),
                (
                    "META-INF/maven/org.slf4j/slf4j-api/pom.properties",
                    b"groupId=org.slf4j\nartifactId=slf4j-api\nversion=2.0.9\n",
                ),
            ],
        );

        let empty_claims: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        #[cfg(unix)]
        let empty_inodes: std::collections::HashSet<(u64, u64)> =
            std::collections::HashSet::new();
        let (out, _) = read_with_claims(
            dir.path(),
            false,
            true,
            &empty_claims,
            #[cfg(unix)]
            &empty_inodes,
            Some("myapp"),
            &Default::default(),
        );
        let names: Vec<&str> = out.iter().map(|e| e.name.as_str()).collect();
        assert!(
            !names.contains(&"myapp"),
            "primary coord matching scan target must be suppressed: {names:?}",
        );
        assert!(
            names.contains(&"guava"),
            "vendored guava must still emit: {names:?}",
        );
        assert!(
            names.contains(&"slf4j-api"),
            "vendored slf4j-api must still emit: {names:?}",
        );
    }

    #[test]
    fn scan_target_primary_coord_emits_when_artifactid_differs() {
        // Standalone JAR (not a fat-jar — only ONE embedded
        // pom.properties), and scan target doesn't match the
        // primary coord's artifactId. The primary coord must emit
        // normally. This exercises Fix B's target-name gate in
        // isolation: without the fat-jar heuristic firing (M3),
        // suppression only happens when the artifactId matches.
        let dir = tempfile::tempdir().unwrap();
        let jar_path = dir.path().join("myapp.jar");
        write_jar(
            &jar_path,
            &[(
                "META-INF/maven/com.example/myapp/pom.properties",
                b"groupId=com.example\nartifactId=myapp\nversion=1.0.0\n",
            )],
        );

        let empty_claims: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        #[cfg(unix)]
        let empty_inodes: std::collections::HashSet<(u64, u64)> =
            std::collections::HashSet::new();
        let (out, _) = read_with_claims(
            dir.path(),
            false,
            true,
            &empty_claims,
            #[cfg(unix)]
            &empty_inodes,
            Some("other-service"),
            &Default::default(),
        );
        let names: Vec<&str> = out.iter().map(|e| e.name.as_str()).collect();
        assert!(
            names.contains(&"myapp"),
            "primary coord with non-matching target on standalone JAR must emit: {names:?}",
        );
    }

    #[test]
    fn scan_target_none_leaves_behavior_unchanged() {
        // scan_target_name=None, non-fat JAR. Primary coord emits
        // normally — neither heuristic fires.
        let dir = tempfile::tempdir().unwrap();
        let jar_path = dir.path().join("myapp.jar");
        write_jar(
            &jar_path,
            &[(
                "META-INF/maven/com.example/myapp/pom.properties",
                b"groupId=com.example\nartifactId=myapp\nversion=1.0.0\n",
            )],
        );

        let empty_claims: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        #[cfg(unix)]
        let empty_inodes: std::collections::HashSet<(u64, u64)> =
            std::collections::HashSet::new();
        let (out, _) = read_with_claims(
            dir.path(),
            false,
            true,
            &empty_claims,
            #[cfg(unix)]
            &empty_inodes,
            None,
            &Default::default(),
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "myapp");
    }

    // --- Fat-jar heuristic (M3) -----------------------------------------

    #[test]
    fn fat_jar_primary_is_a_component_without_a_target_name() {
        // Spec 1972 (#2022): a fat JAR is no longer the scan's subject for
        // being fat. In a directory of applications every library's fat
        // JAR matched, and every match left the inventory.
        let dir = tempfile::tempdir().unwrap();
        let jar_path = dir.path().join("sbom-fixture.jar");
        write_jar(
            &jar_path,
            &[
                (
                    "META-INF/maven/com.example/sbom-fixture/pom.properties",
                    b"groupId=com.example\nartifactId=sbom-fixture\nversion=1.0.0\n",
                ),
                (
                    "META-INF/maven/com.google.guava/guava/pom.properties",
                    b"groupId=com.google.guava\nartifactId=guava\nversion=32.1.3-jre\n",
                ),
            ],
        );
        let empty_claims: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        #[cfg(unix)]
        let empty_inodes: std::collections::HashSet<(u64, u64)> =
            std::collections::HashSet::new();
        let (out, scan_target) = read_with_claims(
            dir.path(),
            false,
            true,
            &empty_claims,
            #[cfg(unix)]
            &empty_inodes,
            None,
            &Default::default(),
        );
        let names: Vec<&str> = out.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"sbom-fixture"), "{names:?}");
        assert!(names.contains(&"guava"));
        assert!(scan_target.is_none());
    }

    /// Spec 1972: the two remaining rules apply to a directory scan only,
    /// and only the first match leaves the components.
    #[test]
    fn s1972_scan_target_rules_by_scan_mode() {
        let run = |mode: waybill_catalog::options::ScanMode, target: Option<&str>, jars: &[(&str, &str)]| {
            let dir = tempfile::tempdir().unwrap();
            let mut jar_files = Vec::new();
            for (rel, artifact) in jars {
                let path = dir.path().join(rel);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                let props = format!("groupId=dev.waybill.fixture\nartifactId={artifact}\nversion=1.0\n");
                write_jar(
                    &path,
                    &[(&format!("META-INF/maven/dev.waybill.fixture/{artifact}/pom.properties"), props.as_bytes())],
                );
                jar_files.push(path);
            }
            let claims = std::collections::HashSet::new();
            #[cfg(unix)]
            let inodes = std::collections::HashSet::new();
            let (out, coord) = finalize(
                MavenDiscoveredPaths { pom_files: Vec::new(), jar_files },
                dir.path(),
                false,
                true,
                &claims,
                #[cfg(unix)]
                &inodes,
                target,
                mode,
                &Default::default(),
            );
            let names: Vec<String> = out.iter().map(|e| e.name.clone()).collect();
            (names, coord.map(|c| c.artifact))
        };
        use waybill_catalog::options::ScanMode::{Image, Path};
        let root_output = [("target/waybill-fixture-app-1.0.jar", "waybill-fixture-app")];
        let (names, coord) = run(Path, None, &root_output);
        assert_eq!(coord.as_deref(), Some("waybill-fixture-app"));
        assert!(!names.contains(&"waybill-fixture-app".to_string()), "{names:?}");
        let (names, coord) = run(Image, None, &root_output);
        assert!(coord.is_none() && names.contains(&"waybill-fixture-app".to_string()), "{names:?}");
        let nested = [("sub/target/waybill-fixture-sub-1.0.jar", "waybill-fixture-sub")];
        let (names, coord) = run(Path, None, &nested);
        assert!(coord.is_none() && names.contains(&"waybill-fixture-sub".to_string()), "{names:?}");
        let named = [("lib/waybill-fixture-tool-1.0.jar", "waybill-fixture-tool")];
        let (_, coord) = run(Path, Some("waybill-fixture-tool"), &named);
        assert_eq!(coord.as_deref(), Some("waybill-fixture-tool"));
        let (names, coord) = run(Image, Some("waybill-fixture-tool"), &named);
        assert!(coord.is_none() && names.contains(&"waybill-fixture-tool".to_string()), "{names:?}");
        let two = [
            ("a/waybill-fixture-tool-1.0.jar", "waybill-fixture-tool"),
            ("b/waybill-fixture-tool-2.0.jar", "waybill-fixture-tool"),
        ];
        let (names, coord) = run(Path, Some("waybill-fixture-tool"), &two);
        assert!(coord.is_some());
        assert_eq!(names.iter().filter(|n| *n == "waybill-fixture-tool").count(), 1, "the second match stays: {names:?}");
    }

    #[test]
    fn non_fat_jar_primary_still_emits() {
        // Single-entry JAR (not a fat-jar) with no target-name match.
        // Neither heuristic fires — primary emits, scan_target_coord
        // stays None.
        let dir = tempfile::tempdir().unwrap();
        let jar_path = dir.path().join("guava-32.1.3-jre.jar");
        write_jar(
            &jar_path,
            &[(
                "META-INF/maven/com.google.guava/guava/pom.properties",
                b"groupId=com.google.guava\nartifactId=guava\nversion=32.1.3-jre\n",
            )],
        );

        let empty_claims: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        #[cfg(unix)]
        let empty_inodes: std::collections::HashSet<(u64, u64)> =
            std::collections::HashSet::new();
        let (out, scan_target) = read_with_claims(
            dir.path(),
            false,
            true,
            &empty_claims,
            #[cfg(unix)]
            &empty_inodes,
            None,
            &Default::default(),
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "guava");
        assert!(
            scan_target.is_none(),
            "plain-JAR primary must not populate scan_target_coord: {scan_target:?}",
        );
    }

    // Milestone 100: `#[cfg(unix)]` — RPM co-ownership coupling.
    #[cfg(unix)]
    #[test]
    fn fat_jar_primary_claimed_by_rpm_emits_normally() {
        // Post-PR-#2 regression guard (M3 refinement): a fat JAR
        // owned by an OS package-db reader must NOT trigger M3's
        // "this is the scan subject" heuristic. Fedora's
        // `/usr/share/java/guava/guava.jar` bundles `failureaccess`
        // etc. but is a dep of the scan target, not the target
        // itself. Its primary coord must emit with
        // `co_owned_by = Some("rpm")`, and `scan_target_coord`
        // must stay None.
        let dir = tempfile::tempdir().unwrap();
        let share_java = dir.path().join("usr/share/java");
        std::fs::create_dir_all(&share_java).unwrap();
        let jar_path = share_java.join("guava.jar");
        write_jar(
            &jar_path,
            &[
                (
                    "META-INF/maven/com.google.guava/guava/pom.properties",
                    b"groupId=com.google.guava\nartifactId=guava\nversion=32.1.3-jre\n",
                ),
                (
                    "META-INF/maven/com.google.guava/failureaccess/pom.properties",
                    b"groupId=com.google.guava\nartifactId=failureaccess\nversion=1.0.1\n",
                ),
            ],
        );

        let mut claimed: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        claimed.insert(jar_path.clone());
        #[cfg(unix)]
        let claimed_inodes: std::collections::HashSet<(u64, u64)> =
            std::collections::HashSet::new();
        let (out, scan_target) = read_with_claims(
            dir.path(),
            false,
            true,
            &claimed,
            #[cfg(unix)]
            &claimed_inodes,
            None,
            &Default::default(),
        );
        let names: Vec<&str> = out.iter().map(|e| e.name.as_str()).collect();
        assert!(
            names.contains(&"guava"),
            "claimed fat-jar primary must still emit: {names:?}",
        );
        assert!(
            names.contains(&"failureaccess"),
            "shaded child must still emit: {names:?}",
        );
        let guava = out.iter().find(|e| e.name == "guava").unwrap();
        assert_eq!(
            guava.co_owned_by.as_deref(),
            Some("rpm"),
            "primary coord must carry co_owned_by=rpm",
        );
        assert!(
            scan_target.is_none(),
            "claimed fat-jar must NOT promote to metadata.component: {scan_target:?}",
        );
    }

    // --- Sidecar hash helper (sbomqs Integrity lift, Maven) -------------

    use waybill_common::types::hash::HashAlgorithm;

    fn write_sidecar(jar_path: &Path, ext: &str, contents: &str) {
        let sidecar = jar_path.with_extension(format!("jar.{ext}"));
        std::fs::write(sidecar, contents).unwrap();
    }

    #[test]
    fn read_sidecar_prefers_sha512_over_sha256_and_sha1() {
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("myartifact-1.0.jar");
        // Write all three. Each uses a digest of the right length.
        write_sidecar(&jar, "sha1", &"a".repeat(40));
        write_sidecar(&jar, "sha256", &"b".repeat(64));
        write_sidecar(&jar, "sha512", &"c".repeat(128));

        let hash = read_sidecar(&jar).expect("hash returned");
        assert_eq!(hash.algorithm, HashAlgorithm::Sha512);
        assert_eq!(hash.value.as_str(), &"c".repeat(128));
    }

    #[test]
    fn read_sidecar_falls_back_to_sha256_when_sha512_missing() {
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("myartifact-1.0.jar");
        write_sidecar(&jar, "sha1", &"a".repeat(40));
        write_sidecar(&jar, "sha256", &"b".repeat(64));

        let hash = read_sidecar(&jar).expect("hash returned");
        assert_eq!(hash.algorithm, HashAlgorithm::Sha256);
    }

    #[test]
    fn read_sidecar_falls_back_to_sha1_when_others_missing() {
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("myartifact-1.0.jar");
        write_sidecar(&jar, "sha1", &"a".repeat(40));

        let hash = read_sidecar(&jar).expect("hash returned");
        assert_eq!(hash.algorithm, HashAlgorithm::Sha1);
    }

    #[test]
    fn read_sidecar_handles_filename_suffix_in_sidecar_content() {
        // Maven Central + many CI tools emit `<hex>  <filename>` pairs.
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("myartifact-1.0.jar");
        let hex = "b".repeat(64);
        write_sidecar(&jar, "sha256", &format!("{hex}  myartifact-1.0.jar\n"));
        let hash = read_sidecar(&jar).expect("hash returned");
        assert_eq!(hash.value.as_str(), &hex);
    }

    #[test]
    fn read_sidecar_returns_none_when_no_sidecar() {
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("myartifact-1.0.jar");
        // No sidecar files at all.
        assert!(read_sidecar(&jar).is_none());
    }

    #[test]
    fn read_sidecar_skips_invalid_hex() {
        // A sidecar with garbage content should fall through to the
        // next algorithm rather than be silently accepted.
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("myartifact-1.0.jar");
        write_sidecar(&jar, "sha512", "not_hex_garbage_zzz");
        write_sidecar(&jar, "sha256", &"b".repeat(64));
        let hash = read_sidecar(&jar).expect("hash returned");
        assert_eq!(hash.algorithm, HashAlgorithm::Sha256);
    }

    #[test]
    fn read_artifact_hash_resolves_through_cache_root() {
        let dir = tempfile::tempdir().unwrap();
        // Plant <root>/com/example/myapp/1.0.0/myapp-1.0.0.jar.sha256
        let artifact_dir = dir.path().join("com/example/myapp/1.0.0");
        std::fs::create_dir_all(&artifact_dir).unwrap();
        let jar = artifact_dir.join("myapp-1.0.0.jar");
        let hex = "f".repeat(64);
        write_sidecar(&jar, "sha256", &hex);

        let cache = MavenRepoCache::for_tests(vec![dir.path().to_path_buf()]);
        let hashes = cache.read_artifact_hashes("com.example", "myapp", "1.0.0").hashes;
        assert_eq!(hashes.len(), 1);
        assert_eq!(hashes[0].value.as_str(), &hex);
    }

    /// Spec 1986 (#2117, research R7): the sidecar and the JAR come from one
    /// root, the first that holds the JAR; the kind of root is reported.
    #[test]
    fn spec1986_hashes_come_from_the_root_that_holds_the_jar() {
        let tree = tempfile::tempdir().unwrap();
        let host = tempfile::tempdir().unwrap();
        let rel = "com/example/myapp/1.0.0/myapp-1.0.0.jar";
        std::fs::create_dir_all(tree.path().join("com/example/myapp/1.0.0")).unwrap();
        write_sidecar(&tree.path().join(rel), "sha1", &"1".repeat(40));
        std::fs::create_dir_all(host.path().join("com/example/myapp/1.0.0")).unwrap();
        std::fs::write(host.path().join(rel), b"PK").unwrap();
        write_sidecar(&host.path().join(rel), "sha1", &"2".repeat(40));
        let mut cache = MavenRepoCache::for_tests(vec![tree.path().to_path_buf()]);
        cache.host_roots = vec![host.path().to_path_buf()];
        let got = cache.read_artifact_hashes("com.example", "myapp", "1.0.0");
        assert_eq!(got.root, Some(RootKind::Host));
        assert_eq!(got.path, rel);
        assert!(got.hashes.iter().any(|h| h.value.as_str() == "2".repeat(40)), "{:?}", got.hashes);
        assert!(!got.hashes.iter().any(|h| h.value.as_str() == "1".repeat(40)), "a tree sidecar paired with the host's JAR");
        assert!(got.host_record().is_some());
        // A sidecar alone, with no JAR anywhere, is still read, from its root.
        let only = MavenRepoCache::for_tests(vec![tree.path().to_path_buf()]);
        let got = only.read_artifact_hashes("com.example", "myapp", "1.0.0");
        assert_eq!(got.root, Some(RootKind::Tree));
        assert!(got.host_record().is_none());
    }

    /// Spec 1986 (research R7): C345 is one element per source file, sorted,
    /// each `decided` ordered; a scope from another source than the version
    /// is kept.
    #[test]
    fn spec1986_management_records_are_one_element_per_source() {
        let host = |p: &str| ManagementSource::HostRepository { pom: p.to_string() };
        let mut a = std::collections::BTreeMap::new();
        add_management_records(&mut a, management_record(Some(&host("x/p/1/p-1.pom")), Some(&ManagementSource::DepsDev { parent: "g:b:2".into() })));
        add_management_records(&mut a, Some(("host-repository".to_string(), "x/d/1/d-1.jar".to_string(), "hashes")));
        assert_eq!(
            a["waybill:management-source"],
            serde_json::json!([
                {"source": "deps.dev", "from": "g:b:2", "decided": ["scope"]},
                {"source": "host-repository", "from": "x/d/1/d-1.jar", "decided": ["hashes"]},
                {"source": "host-repository", "from": "x/p/1/p-1.pom", "decided": ["version"]}
            ])
        );
        let mut b = std::collections::BTreeMap::new();
        add_management_records(&mut b, management_record(Some(&host("x/p/1/p-1.pom")), Some(&host("x/p/1/p-1.pom"))));
        assert_eq!(b["waybill:management-source"], serde_json::json!([{"source": "host-repository", "from": "x/p/1/p-1.pom", "decided": ["version", "scope"]}]));
        let mut c = std::collections::BTreeMap::new();
        add_management_records(&mut c, management_record(Some(&ManagementSource::Tree), None));
        assert!(c.is_empty());
    }

    #[test]
    fn read_artifact_hash_returns_empty_when_no_cache_roots() {
        let cache = MavenRepoCache::for_tests(vec![]);
        let hashes = cache.read_artifact_hashes("com.example", "myapp", "1.0.0").hashes;
        assert!(hashes.is_empty());
    }

    // --- walk_rootfs_poms ----------------------------------------------
    // (reuses the existing `write_cached_pom` helper defined higher up
    // in this tests module)

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_rootfs_poms_finds_multiple_cached_artifacts() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().to_path_buf();
        write_cached_pom(
            &repo_root,
            "com.example",
            "alpha",
            "1.0.0",
            r#"<project><groupId>com.example</groupId><artifactId>alpha</artifactId><version>1.0.0</version></project>"#,
        );
        write_cached_pom(
            &repo_root,
            "org.sample",
            "beta",
            "2.1.5",
            r#"<project><groupId>org.sample</groupId><artifactId>beta</artifactId><version>2.1.5</version></project>"#,
        );

        let cache = MavenRepoCache::for_tests(vec![repo_root]);
        let coords = cache.walk_rootfs_poms(1000);

        assert_eq!(coords.len(), 2, "expected both cached coords: {coords:?}");
        assert!(coords.contains(&(
            "com.example".to_string(),
            "alpha".to_string(),
            "1.0.0".to_string()
        )));
        assert!(coords.contains(&(
            "org.sample".to_string(),
            "beta".to_string(),
            "2.1.5".to_string()
        )));
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_rootfs_poms_skips_host_scoped_roots() {
        // A cache whose only root is in `host_roots` should produce
        // zero seeds even if the directory contains cached .pom files.
        // This is the invariant that prevents `$HOME/.m2` from
        // leaking into the scan output.
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().to_path_buf();
        write_cached_pom(
            &repo_root,
            "com.example",
            "alpha",
            "1.0.0",
            r#"<project><groupId>com.example</groupId><artifactId>alpha</artifactId><version>1.0.0</version></project>"#,
        );
        let cache = MavenRepoCache {
            rootfs_roots: Vec::new(),
            host_roots: vec![repo_root.clone()],
            host_requested: true,
            online: None,
        };
        let coords = cache.walk_rootfs_poms(1000);
        assert!(
            coords.is_empty(),
            "host-scoped root must not be walked unconditionally: {coords:?}"
        );
        // But read_pom still finds host-cached artifacts — the BFS
        // path consults host caches even when the walk ignores them.
        assert!(cache
            .read_pom("com.example", "alpine", "1.0.0")
            .is_none());
        assert!(cache.read_pom("com.example", "alpha", "1.0.0").is_some());
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_rootfs_poms_ignores_sibling_non_pom_files() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().to_path_buf();
        write_cached_pom(
            &repo_root,
            "com.example",
            "alpha",
            "1.0.0",
            r#"<project><groupId>com.example</groupId><artifactId>alpha</artifactId><version>1.0.0</version></project>"#,
        );
        // Sibling files that live alongside a real .pom in .m2: a
        // sources-classifier pom variant, maven-metadata, sidecars.
        // None of these should produce coords.
        let dir_path = repo_root.join("com/example/alpha/1.0.0");
        std::fs::write(dir_path.join("alpha-1.0.0.jar"), b"").unwrap();
        std::fs::write(dir_path.join("alpha-1.0.0.jar.sha1"), b"deadbeef").unwrap();
        std::fs::write(dir_path.join("alpha-1.0.0-sources.pom"), b"").unwrap();
        std::fs::write(dir_path.join("maven-metadata.xml"), b"").unwrap();

        let cache = MavenRepoCache::for_tests(vec![repo_root]);
        let coords = cache.walk_rootfs_poms(1000);
        assert_eq!(coords, vec![(
            "com.example".to_string(),
            "alpha".to_string(),
            "1.0.0".to_string()
        )]);
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_rootfs_poms_truncates_at_cap() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().to_path_buf();
        for i in 0..5 {
            write_cached_pom(
                &repo_root,
                "com.example",
                "alpha",
                &format!("{i}.0"),
                &format!(
                    "<project><groupId>com.example</groupId><artifactId>alpha</artifactId><version>{i}.0</version></project>",
                ),
            );
        }
        let cache = MavenRepoCache::for_tests(vec![repo_root]);
        let coords = cache.walk_rootfs_poms(3);
        assert_eq!(coords.len(), 3, "cap=3 must truncate 5 cached poms");
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_rootfs_poms_handles_deep_group_paths() {
        let dir = tempfile::tempdir().unwrap();
        let repo_root = dir.path().to_path_buf();
        write_cached_pom(
            &repo_root,
            "org.apache.commons.collections",
            "commons-collections4",
            "4.4",
            r#"<project><groupId>org.apache.commons.collections</groupId><artifactId>commons-collections4</artifactId><version>4.4</version></project>"#,
        );
        let cache = MavenRepoCache::for_tests(vec![repo_root]);
        let coords = cache.walk_rootfs_poms(1000);
        assert_eq!(coords, vec![(
            "org.apache.commons.collections".to_string(),
            "commons-collections4".to_string(),
            "4.4".to_string(),
        )]);
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_rootfs_poms_empty_cache_returns_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let cache = MavenRepoCache::for_tests(vec![dir.path().to_path_buf()]);
        assert!(cache.walk_rootfs_poms(1000).is_empty());
    }

    #[test]
    fn coord_from_m2_path_rejects_malformed_paths() {
        let root = Path::new("/fake/root");
        // Short path (missing group segment entirely)
        assert!(coord_from_m2_path(root, Path::new("/fake/root/a/1.0/a-1.0.pom")).is_none());
        // File name doesn't match artifact-version.pom
        assert!(coord_from_m2_path(
            root,
            Path::new("/fake/root/com/example/a/1.0/OTHER.pom")
        )
        .is_none());
        // Well-formed path — accepts.
        assert_eq!(
            coord_from_m2_path(
                root,
                Path::new("/fake/root/com/example/a/1.0/a-1.0.pom"),
            ),
            Some(("com.example".to_string(), "a".to_string(), "1.0".to_string()))
        );
    }

    /// FR-002b unit coverage: exercises every branch of
    /// [`ancestor_classes_present`] — unshaded hit, shade-leaf hit,
    /// shared-namespace suppresses unshaded hit, generic-leaf
    /// disables shade-leaf check, and no-evidence drop.
    #[test]
    fn filter_ancestors_bytecode_presence_dispositions() {
        let primary_group = "org.apache.maven.surefire";
        let class_paths: Vec<String> = vec![
            // Primary's own classes under its reactor namespace.
            "org/apache/maven/surefire/booter/Provider.class".to_string(),
            "org/apache/maven/surefire/providerapi/Provider.class".to_string(),
            // Shaded ancestor at a distinctive leaf.
            "org/apache/maven/surefire/shared/compress/ArchiveStream.class".to_string(),
            // Unshaded ancestor at its original group path (different namespace).
            "com/thoughtworks/qdox/JavaProjectBuilder.class".to_string(),
            // Generic-leaf shade fragment — must NOT count on its own.
            "org/apache/maven/surefire/shared/io/IOUtils.class".to_string(),
        ];

        // 1. Shaded hit — distinctive leaf "compress" from artifact_id.
        let ancestor = ShadeAncestor {
            group_id: "org.apache.commons".to_string(),
            artifact_id: "commons-compress".to_string(),
            classifier: None,
            version: "1.23.0".to_string(),
            license: None,
        };
        assert!(
            ancestor_classes_present(&ancestor, primary_group, &class_paths),
            "shade-leaf match should emit"
        );

        // 2. Unshaded hit — ancestor in a disjoint namespace.
        let ancestor = ShadeAncestor {
            group_id: "com.thoughtworks.qdox".to_string(),
            artifact_id: "qdox".to_string(),
            classifier: None,
            version: "2.0.0".to_string(),
            license: None,
        };
        assert!(
            ancestor_classes_present(&ancestor, primary_group, &class_paths),
            "unshaded group-path match in disjoint namespace should emit"
        );

        // 3. Shared namespace suppresses unshaded — sibling reactor
        //    artifact's classes at the primary's group path are not
        //    evidence of ancestor bytecode. Leaf "api" is generic, so
        //    shade-leaf check is disabled too → drop.
        let ancestor = ShadeAncestor {
            group_id: "org.apache.maven.surefire".to_string(),
            artifact_id: "surefire-api".to_string(),
            classifier: None,
            version: "3.2.2".to_string(),
            license: None,
        };
        assert!(
            !ancestor_classes_present(&ancestor, primary_group, &class_paths),
            "shared-namespace ancestor with generic leaf must not emit"
        );

        // 4. Generic-leaf ancestor in a disjoint namespace — unshaded
        //    path absent, shade-leaf "io" is generic → drop.
        let ancestor = ShadeAncestor {
            group_id: "org.apache.commons".to_string(),
            artifact_id: "commons-io".to_string(),
            classifier: None,
            version: "2.12.0".to_string(),
            license: None,
        };
        assert!(
            !ancestor_classes_present(&ancestor, primary_group, &class_paths),
            "generic-leaf ancestor without unshaded evidence must not emit"
        );

        // 5. No evidence at all — disjoint namespace, no unshaded
        //    path, distinctive leaf "fake" absent from any class path.
        let ancestor = ShadeAncestor {
            group_id: "com.example".to_string(),
            artifact_id: "widget-fake".to_string(),
            classifier: None,
            version: "1.0.0".to_string(),
            license: None,
        };
        assert!(
            !ancestor_classes_present(&ancestor, primary_group, &class_paths),
            "no evidence must not emit"
        );
    }

    /// Parent-child reactor relationships count as shared namespace
    /// even when the group_ids aren't identical.
    #[test]
    fn shares_group_namespace_recognizes_parent_child() {
        // Same group.
        assert!(shares_group_namespace(
            "org.apache.maven.surefire",
            "org.apache.maven.surefire"
        ));
        // Parent contains child.
        assert!(shares_group_namespace(
            "org.apache.maven.surefire.plugin",
            "org.apache.maven.surefire"
        ));
        // Child is a subnamespace of parent.
        assert!(shares_group_namespace(
            "org.apache.maven.surefire",
            "org.apache.maven.surefire.plugin"
        ));
        // Disjoint groups.
        assert!(!shares_group_namespace("org.apache.commons", "org.apache.maven.surefire"));
        // Lexical prefix without the dot boundary — should NOT share.
        assert!(!shares_group_namespace("org.example.foo", "org.example.foobar"));
    }

    /// Milestone 054 SC-002 + FR-009: walker terminates promptly on
    /// a synthesized minimal symlink-loop fixture instead of hanging.
    ///
    /// Milestone 100: `#[cfg(unix)]` — POSIX-only symlink API.
    #[cfg(unix)]
    #[test]
    fn walks_symlink_loop_without_hanging() {
        let tmp = tempfile::tempdir().unwrap();
        let loop_dir = tmp.path().join("loop");
        std::fs::create_dir_all(&loop_dir).unwrap();
        std::os::unix::fs::symlink(&loop_dir, loop_dir.join("link")).unwrap();
        let (poms, jars) = find_maven_artifacts(tmp.path(), &Default::default());
        assert!(poms.is_empty());
        assert!(jars.is_empty());
    }

    // ============================================================
    // Milestone 130 US2 — nested-JAR recursion tests.
    // ============================================================

    /// Synthesize an in-memory JAR (returns raw bytes) carrying the
    /// supplied META-INF/maven coord. Useful for embedding as a nested
    /// entry inside a parent JAR.
    fn build_inner_jar_bytes(group: &str, artifact: &str, version: &str) -> Vec<u8> {
        use std::io::Write;
        let cursor = std::io::Cursor::new(Vec::<u8>::new());
        let mut zip = zip::ZipWriter::new(cursor);
        let options = zip::write::FileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let props_name =
            format!("META-INF/maven/{group}/{artifact}/pom.properties");
        let props_body = format!(
            "groupId={group}\nartifactId={artifact}\nversion={version}\n"
        );
        zip.start_file(props_name, options).unwrap();
        zip.write_all(props_body.as_bytes()).unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn nested_jar_with_pom_properties_emits_maven_jar_nested_annotation() {
        // Spring Boot uber JAR shape: outer JAR's own pom.properties +
        // BOOT-INF/lib/<dep>.jar carrying the dep's pom.properties.
        let inner = build_inner_jar_bytes("org.example", "depA", "1.2.3");
        let outer = write_jar_with_entries(&[
            (
                "META-INF/maven/com.example.app/myapp/pom.properties",
                &pom_properties("com.example.app", "myapp", "0.1.0"),
            ),
            ("BOOT-INF/lib/depA-1.2.3.jar", &inner),
        ]);
        let meta = walk_jar_maven_meta(outer.path());
        // 1 top-level (myapp) + 1 nested (depA) = 2.
        assert_eq!(meta.len(), 2, "{meta:?}");
        let nested = meta
            .iter()
            .find(|m| m.coord.artifact_id == "depA")
            .expect("nested depA entry present");
        // Nested entries are never primary — bypasses outer-JAR
        // scan-target heuristics in the orchestrator.
        assert!(!nested.is_primary);
        // waybill:source-mechanism annotation per FR-015.
        let mech = nested
            .extra_annotations
            .get("waybill:source-mechanism")
            .and_then(|v| v.as_str());
        assert_eq!(mech, Some("maven-jar-nested"));
        // Milestone 145 US3 (T017 / Option 2b): the JAR-URL
        // `!`-separator value is stamped under the RENAMED key
        // `waybill:source-files-nested-url` to avoid colliding with
        // the field-derived `waybill:source-files` (which carries the
        // rootfs-relative JAR path from `c.evidence.source_file_paths`).
        // Pre-145 this assertion read `waybill:source-files`.
        let sf = nested
            .extra_annotations
            .get("waybill:source-files-nested-url")
            .and_then(|v| v.as_str())
            .unwrap();
        assert!(sf.ends_with("!BOOT-INF/lib/depA-1.2.3.jar"), "got: {sf}");
        // Belt-and-suspenders: the OLD key MUST NOT appear post-145.
        assert!(
            !nested.extra_annotations.contains_key("waybill:source-files"),
            "FR-009 violation: nested-JAR reader still stamps the legacy \
             `waybill:source-files` key — should have moved to \
             `waybill:source-files-nested-url` per milestone 145 US3"
        );
        // Top-level entry has NO walker annotations — byte-identity
        // preservation per SC-005. (We don't assert `is_primary` here
        // because the tempfile's randomized stem can't match the
        // myapp coord — that's a property of the test fixture, not
        // the production primary-coord heuristic.)
        let top = meta
            .iter()
            .find(|m| m.coord.artifact_id == "myapp")
            .expect("top-level myapp entry present");
        assert!(top.extra_annotations.is_empty());
    }

    #[test]
    fn deeply_nested_archives_recurse_with_chained_url_separator() {
        // Build an EAR > WAR > JAR > inner-JAR 4-level chain.
        let leaf = build_inner_jar_bytes("org.deep", "leaf", "4.0.0");
        let level3 = {
            use std::io::Write;
            let cursor = std::io::Cursor::new(Vec::<u8>::new());
            let mut zip = zip::ZipWriter::new(cursor);
            let opts = zip::write::FileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file("nested-level3.jar", opts).unwrap();
            zip.write_all(&leaf).unwrap();
            zip.finish().unwrap().into_inner()
        };
        let level2 = {
            use std::io::Write;
            let cursor = std::io::Cursor::new(Vec::<u8>::new());
            let mut zip = zip::ZipWriter::new(cursor);
            let opts = zip::write::FileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file("WEB-INF/lib/level3.war", opts).unwrap();
            zip.write_all(&level3).unwrap();
            zip.finish().unwrap().into_inner()
        };
        let outer = write_jar_with_entries(&[
            ("modules/level2.ear", &level2),
        ]);
        let meta = walk_jar_maven_meta(outer.path());
        let leaf_meta = meta
            .iter()
            .find(|m| m.coord.artifact_id == "leaf")
            .expect("leaf entry at 4 levels deep present");
        // Milestone 145 US3 (T017): renamed key, see sibling test above.
        let sf = leaf_meta
            .extra_annotations
            .get("waybill:source-files-nested-url")
            .and_then(|v| v.as_str())
            .unwrap();
        // Path uses the JAR-URL `!`-separator chain.
        assert!(
            sf.contains("modules/level2.ear")
                && sf.contains("!WEB-INF/lib/level3.war")
                && sf.contains("!nested-level3.jar"),
            "got: {sf}"
        );
    }

    #[test]
    fn zip_entries_inside_jar_are_not_descended_into() {
        // Per clarification Q2: `.zip` entries MUST NOT trigger
        // recursion (false-positive risk on maven-assembly-plugin
        // distribution archives).
        let inner_zip = build_inner_jar_bytes("org.skip", "zipdep", "0.0.0");
        let outer = write_jar_with_entries(&[
            ("META-INF/maven/com.example/host/pom.properties",
             &pom_properties("com.example", "host", "1.0")),
            ("dist/inner.zip", &inner_zip),
        ]);
        let meta = walk_jar_maven_meta(outer.path());
        // Only the top-level host entry — zipdep is NOT descended into.
        assert_eq!(meta.len(), 1, "{meta:?}");
        assert_eq!(meta[0].coord.artifact_id, "host");
    }

    #[test]
    fn nested_archive_cycle_detected_via_sha256_visited_set() {
        // Build a JAR whose nested entry IS the same JAR's bytes.
        // First write the inner bytes, then construct the outer with
        // a copy as a nested entry — the SHA-256 visited set should
        // catch the self-reference and skip the recursion.
        let inner_self = write_jar_with_entries(&[
            ("META-INF/maven/c.y/cycle/pom.properties",
             &pom_properties("c.y", "cycle", "1.0")),
        ]);
        let inner_bytes = std::fs::read(inner_self.path()).unwrap();
        let outer = write_jar_with_entries(&[
            ("META-INF/maven/c.y/cycle/pom.properties",
             &pom_properties("c.y", "cycle", "1.0")),
            ("BOOT-INF/lib/cycle.jar", &inner_bytes),
        ]);
        let meta = walk_jar_maven_meta(outer.path());
        // The same (group, artifact, version) coord appears at both
        // the top level AND inside the nested JAR. Important property
        // for this test: the call MUST NOT hang (cycle detection
        // bounds it) and MUST return at least the top-level entry.
        // The nested entry MAY appear (if the inner bytes differ from
        // the outer file's bytes — they typically do due to ZIP
        // central-directory ordering / temp-file metadata).
        assert!(!meta.is_empty(), "expected at least one entry; got: {meta:?}");
        let cycle_count = meta
            .iter()
            .filter(|m| m.coord.artifact_id == "cycle")
            .count();
        assert!(cycle_count >= 1);
    }

    // ============================================================
    // Milestone 131 US2b — nested-JAR <licenses> extraction tests.
    // ============================================================

    /// Build an inner JAR carrying BOTH `pom.properties` AND `pom.xml`
    /// where the pom.xml declares `<licenses><license><name>...</name>`.
    fn build_inner_jar_with_licenses(
        group: &str,
        artifact: &str,
        version: &str,
        licenses: &[&str],
    ) -> Vec<u8> {
        use std::io::Write;
        let cursor = std::io::Cursor::new(Vec::<u8>::new());
        let mut zip = zip::ZipWriter::new(cursor);
        let options = zip::write::FileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let props_name =
            format!("META-INF/maven/{group}/{artifact}/pom.properties");
        let props_body = format!(
            "groupId={group}\nartifactId={artifact}\nversion={version}\n"
        );
        zip.start_file(props_name, options).unwrap();
        zip.write_all(props_body.as_bytes()).unwrap();
        let licenses_xml = licenses
            .iter()
            .map(|n| format!(
                "    <license><name>{n}</name></license>"
            ))
            .collect::<Vec<_>>()
            .join("\n");
        let pom_xml_body = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<project>
  <groupId>{group}</groupId>
  <artifactId>{artifact}</artifactId>
  <version>{version}</version>
  <licenses>
{licenses_xml}
  </licenses>
</project>
"#
        );
        let xml_name = format!("META-INF/maven/{group}/{artifact}/pom.xml");
        zip.start_file(xml_name, options).unwrap();
        zip.write_all(pom_xml_body.as_bytes()).unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn parse_pom_xml_extracts_licenses_names_in_order() {
        let body = br#"<?xml version="1.0"?>
<project>
  <licenses>
    <license><name>Apache-2.0</name><url>http://example/apache</url></license>
    <license><name>MIT</name></license>
  </licenses>
</project>"#;
        let doc = parse_pom_xml(body);
        assert_eq!(doc.licenses, vec!["Apache-2.0".to_string(), "MIT".to_string()]);
    }

    #[test]
    fn parse_pom_xml_no_licenses_block_is_empty_vec() {
        let body = br#"<?xml version="1.0"?>
<project><groupId>g</groupId><artifactId>a</artifactId><version>1.0</version></project>"#;
        let doc = parse_pom_xml(body);
        assert!(doc.licenses.is_empty());
    }

    #[test]
    fn nested_jar_pom_xml_licenses_flow_through_to_nested_meta_annotations() {
        // Build a Spring Boot uber JAR shape with a nested dep JAR
        // whose pom.xml declares <licenses><license><name>Apache-2.0</name>.
        let inner = build_inner_jar_with_licenses(
            "org.example",
            "depA",
            "1.2.3",
            &["Apache-2.0"],
        );
        let outer = write_jar_with_entries(&[
            (
                "META-INF/maven/com.example.app/myapp/pom.properties",
                &pom_properties("com.example.app", "myapp", "0.1.0"),
            ),
            ("BOOT-INF/lib/depA-1.2.3.jar", &inner),
        ]);
        let meta = walk_jar_maven_meta(outer.path());
        let nested = meta
            .iter()
            .find(|m| m.coord.artifact_id == "depA")
            .expect("nested depA entry present");
        // Plumbing annotation carries the raw <name> strings as JSON.
        let raw = nested
            .extra_annotations
            .get("waybill:nested-licenses")
            .and_then(|v| v.as_array())
            .expect("waybill:nested-licenses array present");
        assert_eq!(raw.len(), 1);
        assert_eq!(raw[0].as_str(), Some("Apache-2.0"));
    }

    #[test]
    fn nested_jar_no_pom_xml_licenses_emits_no_nested_licenses_annotation() {
        let inner = build_inner_jar_bytes("org.example", "depB", "2.0.0");
        let outer = write_jar_with_entries(&[
            (
                "META-INF/maven/com.example.app/myapp/pom.properties",
                &pom_properties("com.example.app", "myapp", "0.1.0"),
            ),
            ("BOOT-INF/lib/depB-2.0.0.jar", &inner),
        ]);
        let meta = walk_jar_maven_meta(outer.path());
        let nested = meta
            .iter()
            .find(|m| m.coord.artifact_id == "depB")
            .expect("nested depB entry present");
        assert!(
            !nested
                .extra_annotations
                .contains_key("waybill:nested-licenses"),
            "no <licenses> in pom.xml MUST mean no annotation; got: {:?}",
            nested.extra_annotations
        );
    }

    // ── Milestone 184 US1 — <optional> parser + classifier tests ─────

    #[test]
    fn parse_pom_xml_extracts_optional_true() {
        let pom = r#"<?xml version="1.0" encoding="UTF-8"?>
<project>
  <modelVersion>4.0.0</modelVersion>
  <groupId>org.example</groupId>
  <artifactId>app</artifactId>
  <version>1.0</version>
  <dependencies>
    <dependency>
      <groupId>org.example</groupId>
      <artifactId>optional-dep</artifactId>
      <version>1.0</version>
      <optional>true</optional>
    </dependency>
  </dependencies>
</project>"#;
        let doc = parse_pom_xml(pom.as_bytes());
        assert_eq!(doc.dependencies.len(), 1);
        assert!(doc.dependencies[0].optional, "expected optional == true");
    }

    #[test]
    fn parse_pom_xml_optional_false_or_absent_stays_false() {
        let pom = r#"<?xml version="1.0" encoding="UTF-8"?>
<project>
  <modelVersion>4.0.0</modelVersion>
  <groupId>org.example</groupId>
  <artifactId>app</artifactId>
  <version>1.0</version>
  <dependencies>
    <dependency>
      <groupId>org.example</groupId>
      <artifactId>explicit-false</artifactId>
      <version>1.0</version>
      <optional>false</optional>
    </dependency>
    <dependency>
      <groupId>org.example</groupId>
      <artifactId>absent-optional</artifactId>
      <version>1.0</version>
    </dependency>
    <dependency>
      <groupId>org.example</groupId>
      <artifactId>whitespace-optional</artifactId>
      <version>1.0</version>
      <optional>  </optional>
    </dependency>
  </dependencies>
</project>"#;
        let doc = parse_pom_xml(pom.as_bytes());
        assert_eq!(doc.dependencies.len(), 3);
        for d in &doc.dependencies {
            assert!(
                !d.optional,
                "dep `{}` should have optional == false, got true",
                d.artifact_id
            );
        }
    }

    // ── Classifier tests — pom_dep_to_entry ──────────────────────────

    fn m184_test_dep(scope: Option<&str>, optional: bool) -> PomDependency {
        PomDependency {
            group_id: "org.example".to_string(),
            artifact_id: "some-artifact".to_string(),
            version: Some("1.0".to_string()),
            scope: scope.map(|s| s.to_string()),
            dep_type: None,
            optional,
            profile: None,
        }
    }

    #[test]
    fn pom_dep_to_entry_optional_true_default_scope_classifies_as_optional() {
        let dep = m184_test_dep(None, /*optional=*/ true);
        let doc = PomXmlDocument::default();
        let entry = pom_dep_to_entry(&dep, &doc, "/pom.xml", true, None, None)
            .expect("entry constructed");
        assert_eq!(
            entry.lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Optional),
        );
        assert_eq!(
            entry
                .extra_annotations
                .get("waybill:optional-derivation"),
            Some(&serde_json::Value::String(
                "maven-optional-element".to_string()
            )),
        );
    }

    #[test]
    fn pom_dep_to_entry_optional_true_scope_test_stays_test() {
        // Decision 2 test-wins-over-optional pin: <scope>test</scope>
        // MUST classify as Test regardless of <optional>true</optional>;
        // the derivation annotation MUST NOT be emitted.
        let dep = m184_test_dep(Some("test"), /*optional=*/ true);
        let doc = PomXmlDocument::default();
        let entry = pom_dep_to_entry(&dep, &doc, "/pom.xml", /*include_dev=*/ true, None, None)
            .expect("entry constructed");
        assert_eq!(
            entry.lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Test),
        );
        assert!(!entry
            .extra_annotations
            .contains_key("waybill:optional-derivation"));
    }

    #[test]
    fn pom_dep_to_entry_optional_true_scope_provided_stays_build() {
        // Decision 2 provided-wins-over-optional pin.
        let dep = m184_test_dep(Some("provided"), /*optional=*/ true);
        let doc = PomXmlDocument::default();
        let entry = pom_dep_to_entry(&dep, &doc, "/pom.xml", true, None, None)
            .expect("entry constructed");
        assert_eq!(
            entry.lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Build),
        );
        assert!(!entry
            .extra_annotations
            .contains_key("waybill:optional-derivation"));
    }

    #[test]
    fn pom_dep_to_entry_optional_false_stays_runtime() {
        let dep = m184_test_dep(None, /*optional=*/ false);
        let doc = PomXmlDocument::default();
        let entry = pom_dep_to_entry(&dep, &doc, "/pom.xml", true, None, None)
            .expect("entry constructed");
        assert_eq!(
            entry.lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Runtime),
        );
        assert!(!entry
            .extra_annotations
            .contains_key("waybill:optional-derivation"));
    }

    #[test]
    fn pom_dep_to_entry_optional_absent_stays_runtime() {
        // Regression pin: pre-m184 behavior for a default-scope dep
        // with `optional: false` MUST be byte-identical (Runtime, no
        // annotation).
        let dep = m184_test_dep(Some("compile"), /*optional=*/ false);
        let doc = PomXmlDocument::default();
        let entry = pom_dep_to_entry(&dep, &doc, "/pom.xml", true, None, None)
            .expect("entry constructed");
        assert_eq!(
            entry.lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Runtime),
        );
        assert!(!entry
            .extra_annotations
            .contains_key("waybill:optional-derivation"));
    }

    // ── Milestone 191 (#558) — build_maven_purl versionless shape ──

    #[test]
    fn build_maven_purl_empty_version_emits_versionless_shape() {
        let p = build_maven_purl("org.apache.commons", "commons-lang3", "")
            .expect("empty-version permitted");
        assert_eq!(p.as_str(), "pkg:maven/org.apache.commons/commons-lang3");
    }

    #[test]
    fn build_maven_purl_nonempty_version_byte_identical_to_pre_m191() {
        let p = build_maven_purl("org.apache.commons", "commons-lang3", "3.14.0")
            .expect("non-empty");
        assert_eq!(
            p.as_str(),
            "pkg:maven/org.apache.commons/commons-lang3@3.14.0"
        );
    }
}

/// Issue #856 — versions that Maven determines from
/// `<dependencyManagement>` or from a module's inherited coordinates
/// were emitted as `@unknown`.
///
/// These tests deliberately run the PRODUCTION chain — parse, build the
/// effective POM, then emit — rather than hand-constructing an
/// `EffectivePom`. A unit test that builds one by hand
/// (`resolve_dep_version_uses_depmgmt_when_version_absent`) passed
/// throughout the entire period this bug was live, because the defect
/// was never in `resolve_dep_version`: it was in which inputs production
/// handed it. A regression test at the wrong level would pass just as
/// uselessly.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod m856_managed_version_tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    const ROOT_POM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>com.example.waybillfixture</groupId>
  <artifactId>reactor</artifactId>
  <version>1.0.0</version>
  <packaging>pom</packaging>
  <modules><module>core</module></modules>
  <dependencyManagement>
    <dependencies>
      <dependency>
        <groupId>com.example.waybillfixture</groupId>
        <artifactId>managed-lib</artifactId>
        <version>4.13.2</version>
      </dependency>
    </dependencies>
  </dependencyManagement>
</project>
"#;

    /// A child that omits `<groupId>`/`<version>` and writes its
    /// sibling reference as `${project.version}` — guice's extensions
    /// do exactly this.
    const CHILD_POM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <parent>
    <groupId>com.example.waybillfixture</groupId>
    <artifactId>reactor</artifactId>
    <version>1.0.0</version>
  </parent>
  <artifactId>reactor-core</artifactId>
  <version>${project.version}</version>
  <dependencies>
    <dependency>
      <groupId>com.example.waybillfixture</groupId>
      <artifactId>managed-lib</artifactId>
    </dependency>
    <dependency>
      <groupId>com.example.waybillfixture</groupId>
      <artifactId>sibling-lib</artifactId>
      <version>${project.version}</version>
    </dependency>
  </dependencies>
</project>
"#;

    fn effective_of(pom: &str) -> EffectivePom {
        let doc = parse_pom_xml(pom.as_bytes());
        let cache = MavenRepoCache::for_tests(Vec::new());
        let store: PomStore = HashMap::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut memo: EffectivePomMemo = HashMap::new();
        build_effective_pom(doc, &cache, &store, &mut seen, &mut memo)
    }

    /// Contract test for the function, NOT a regression guard for the
    /// bug. It passes `Some(&eff)` itself, so it stays green even when
    /// production wires `None` — verified by reverting the call site and
    /// watching this test pass anyway. That is the same weakness as the
    /// pre-existing hand-built-`EffectivePom` test, stated here so the
    /// next reader does not mistake it for coverage it lacks.
    /// `reactor_child_inherits_managed_version_from_the_root_on_disk`
    /// is the test with teeth.
    #[test]
    fn managed_version_reaches_the_emitted_entry() {
        let doc = parse_pom_xml(ROOT_POM.as_bytes());
        let eff = effective_of(ROOT_POM);
        let dep = PomDependency {
            group_id: "com.example.waybillfixture".to_string(),
            artifact_id: "managed-lib".to_string(),
            version: None,
            scope: None,
            dep_type: None,
            optional: false,
            profile: None,
        };
        let entry = pom_dep_to_entry(&dep, &doc, "/pom.xml", true, None, Some(&eff)).unwrap();
        assert!(
            entry.purl.as_str().ends_with("@4.13.2"),
            "a version declared in <dependencyManagement> must reach the emitted PURL; got {}",
            entry.purl.as_str(),
        );
    }

    #[test]
    fn without_an_effective_pom_the_old_behaviour_is_preserved() {
        // The `None` arm must stay byte-identical to pre-#856, or every
        // caller that cannot supply an effective POM changes silently.
        let doc = parse_pom_xml(ROOT_POM.as_bytes());
        let dep = PomDependency {
            group_id: "com.example.waybillfixture".to_string(),
            artifact_id: "managed-lib".to_string(),
            version: None,
            scope: None,
            dep_type: None,
            optional: false,
            profile: None,
        };
        let entry = pom_dep_to_entry(&dep, &doc, "/pom.xml", true, None, None).unwrap();
        assert!(
            entry.purl.as_str().contains("managed-lib"),
            "got {}",
            entry.purl.as_str(),
        );
        // Spec 1984 (FR-012): no version is no version: it was `unknown`,
        // written into the package URL as `@unknown`.
        assert_eq!(entry.version, "");
        assert!(!entry.purl.as_str().contains('@'), "got {}", entry.purl.as_str());
    }

    #[test]
    fn project_version_falls_back_to_the_inherited_parent_version() {
        // `<version>${project.version}</version>` at project level is
        // circular on its face; the module's real version is the
        // parent's. Without the fallback every sibling reference in a
        // guice-shaped reactor resolves to `unknown`.
        let doc = parse_pom_xml(CHILD_POM.as_bytes());
        assert_eq!(
            resolve_maven_property("${project.version}", &doc),
            MavenVersion::Resolved("1.0.0".to_string()),
        );
    }

    #[test]
    fn reactor_child_inherits_managed_version_from_the_root_on_disk() {
        // The end-to-end case, and the one no unit test covered: the
        // child's parent is a sibling FILE in the tree being scanned.
        // Before #856 the parent was resolvable only from a JAR or the
        // M2 cache, so a source checkout could not inherit from its own
        // reactor root.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("pom.xml"), ROOT_POM).unwrap();
        std::fs::create_dir_all(dir.path().join("core")).unwrap();
        std::fs::write(dir.path().join("core/pom.xml"), CHILD_POM).unwrap();

        let excludes = waybill_catalog::exclude_path::ExclusionSet::new_empty();
        let entries = read(dir.path(), /*include_dev=*/ true, &excludes);

        let managed: Vec<_> = entries
            .iter()
            .filter(|e| e.purl.as_str().contains("managed-lib"))
            .collect();
        assert!(!managed.is_empty(), "managed-lib was not emitted at all");
        assert!(
            managed.iter().all(|e| e.version != "unknown"),
            "child module failed to inherit <dependencyManagement> from its reactor root: {:?}",
            managed.iter().map(|e| e.purl.as_str()).collect::<Vec<_>>(),
        );

        let sibling: Vec<_> = entries
            .iter()
            .filter(|e| e.purl.as_str().contains("sibling-lib"))
            .collect();
        assert!(
            sibling.iter().all(|e| e.version != "unknown"),
            "${{project.version}} sibling reference stayed unresolved: {:?}",
            sibling.iter().map(|e| e.purl.as_str()).collect::<Vec<_>>(),
        );
    }
}
