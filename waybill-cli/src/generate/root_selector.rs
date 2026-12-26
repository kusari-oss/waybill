//! Milestone 127 — smarter BOM-subject root selection.
//!
//! See `specs/127-smarter-root-pick/` for the full spec, plan, and
//! data model. Closes #366 (polyglot Go-vs-Maven priority) and
//! #367 (multi-module Go workspace root selection).
//!
//! Today the per-format `metadata.component` / `documentDescribes` /
//! `rootElement` selection in `generate/cyclonedx/metadata.rs`,
//! `generate/spdx/document.rs`, and `generate/spdx/v3_document.rs`
//! each carries its own inline priority ladder. When multiple
//! main-module-tagged components exist (`waybill:component-role:
//! "main-module"`), the existing ladder falls through to either the
//! Maven `scan_target_coord` branch or a `pkg:generic/<target>@0.0.0`
//! placeholder. This is wrong for two reproducible bug classes:
//!
//! - **#366** — polyglot repos where Go + Maven (+ npm) coexist:
//!   today the Maven `scan_target_coord` wins over the Go main-module.
//! - **#367** — multi-module Go workspaces where 50+ nested `go.mod`
//!   files exist: today the count-1 fast path can't fire and the
//!   ladder picks an alphabetic-leaf submodule via the synthetic
//!   placeholder branch.
//!
//! This module is the single source of truth for the new ladder.
//! All three format emitters call into [`select_root`].

use std::path::PathBuf;

use waybill_common::resolution::ResolvedComponent;
use waybill_common::types::purl::Purl;

use super::RootComponentOverride;
use crate::scan_fs::package_db::maven::ScanTargetCoord;

/// Annotation key carrying the main-module role (set by every
/// per-ecosystem main-module emitter).
pub(crate) const COMPONENT_ROLE_KEY: &str = "waybill:component-role";
const MAIN_MODULE_ROLE: &str = "main-module";

/// Annotation key set by [`crate::scan_fs::scan_path`] after readers
/// complete. Carries a `serde_json::Value::Bool`.
pub const IS_WORKSPACE_ROOT_KEY: &str = "waybill:is-workspace-root";

/// Milestone 1377 (#1398) — marks the component the evaluated Nix attribute
/// built: the closure's `graph.root`. Set by the closure tier, read by the
/// [`ScanTargetKind::NixClosure`] rung, never emitted. Carries
/// `serde_json::Value::Bool(true)`.
pub const NIX_EVALUATED_PACKAGE_KEY: &str = "waybill:nix-evaluated-package";

/// FR-003 ecosystem-priority order. Fixed at compile time per
/// research R2. Operators wanting a different order use
/// `--root-name`/`--root-purl-type` per FR-008.
const ECOSYSTEM_PRIORITY: &[&str] = &[
    "golang", "cargo", "maven", "npm", "pip", "gem", "generic",
];

/// One of five enum variants produced by the new selection ladder.
///
/// The two implicit cases (count==1 fast path AND operator override)
/// NEVER produce a [`RootSelectionHeuristic`] — they're handled
/// out-of-band so the existing single-main-module fast path stays
/// byte-identical (SC-003) and the milestone-077 override audit
/// channel remains the right surface for operator-supplied identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootSelectionHeuristic {
    /// FR-002 — exactly one main-module has `is_workspace_root == true`.
    RepoRoot,
    /// FR-003 — multiple main-modules at the repo root; the fixed
    /// ecosystem-priority order picks one.
    EcosystemPriority,
    /// FR-004 — no main-module at the repo root; the longest common
    /// path prefix of main-module manifest paths matches exactly one.
    LongestCommonPrefix,
    /// #1170 — the operator named an explicit image target
    /// (`--image <ref|path>`), so the image IS the subject and a
    /// package found inside its rootfs does not displace it.
    ExplicitScanTarget,
    /// Milestone 1377 (#1398) — a `--nix-closure` scan resolved a closure,
    /// and the derivation the evaluated attribute built is the subject. The
    /// Nix analogue of [`Self::ExplicitScanTarget`]: the operator named the
    /// installable, so a main module found beside it does not displace it.
    NixEvaluatedPackage,
    /// Spec 1543 (#1601) — the one workspace root a reader synthesized for
    /// a workspace at the scan root. It is what was scanned; its members
    /// are its parts, and the ladder below would pick one of them.
    WorkspaceRoot,
    /// Spec 1713 (FR-013) — a TheRock manifest at the scan root names the
    /// release the tree is (`pkg:generic/rocm@<rocm_package_version>`).
    TheRockRelease,
    /// Fallback to the existing Maven JAR-walker `scan_target_coord`.
    MavenScanTargetCoord,
    /// Fallback to `pkg:generic/<target>@0.0.0`.
    SyntheticPlaceholder,
    /// Spec 1977 (#2053): where the placeholder would be, on a `--path`
    /// scan of a clean checkout's top (or with `--repo`/`--git-ref`): the
    /// repository at its commit.
    RepositoryCheckout,
}

impl RootSelectionHeuristic {
    /// Stable string emitted in the annotation `heuristic` field.
    pub fn name(&self) -> &'static str {
        match self {
            Self::RepoRoot => "repo-root-main-module",
            Self::EcosystemPriority => "ecosystem-priority",
            Self::LongestCommonPrefix => "longest-common-prefix",
            Self::ExplicitScanTarget => "explicit-scan-target",
            Self::NixEvaluatedPackage => "nix-evaluated-package",
            Self::WorkspaceRoot => "workspace-root",
            Self::TheRockRelease => "therock-release",
            Self::MavenScanTargetCoord => "maven-scan-target-coord",
            Self::SyntheticPlaceholder => "synthetic-placeholder",
            Self::RepositoryCheckout => "repository-checkout",
        }
    }

    /// Fixed confidence per heuristic. Modeled on waybill's existing
    /// CDX `evidence.identity.confidence` channel. Always in `[0.0, 1.0]`.
    pub fn confidence(&self) -> f64 {
        match self {
            Self::ExplicitScanTarget => 0.99,
            Self::NixEvaluatedPackage => 0.99,
            Self::RepoRoot => 0.95,
            Self::WorkspaceRoot => 0.95,
            Self::TheRockRelease => 0.95,
            Self::LongestCommonPrefix => 0.80,
            Self::EcosystemPriority => 0.70,
            Self::MavenScanTargetCoord => 0.60,
            Self::SyntheticPlaceholder => 0.30,
            Self::RepositoryCheckout => 0.90,
        }
    }
}

/// The elected BOM subject. The selector returns a typed enum rather
/// than a flat `Purl` so the per-format emitters can introspect the
/// kind of subject (e.g., to populate `bom-ref` vs. SPDXID).
#[derive(Debug, Clone)]
pub enum ResolvedRootSubject {
    /// Index into the slice passed to [`select_root`].
    MainModule(usize),
    /// Maven coord synthesized by the JAR walker. The caller pulls
    /// the actual coord from `scan_target_coord` (it's identical to
    /// the input).
    MavenCoord,
    /// `pkg:generic/<target>@0.0.0` placeholder.
    SyntheticPlaceholder { name: String, version: String },
    /// Operator override (milestone 077 + #358). The selector
    /// short-circuits at the top of the ladder when override is
    /// active; emitters then read `RootComponentOverride` for the
    /// full per-format expansion.
    OperatorOverride,
    /// Spec 1977: the repository, where the placeholder would otherwise
    /// be. Synthesized like the placeholder (not one of the components),
    /// and treated as it is everywhere but its identity.
    Repository(Box<crate::scan_fs::repository::RepositorySubject>),
}

impl ResolvedRootSubject {
    /// The repository subject, if this is one.
    pub fn repository(&self) -> Option<&crate::scan_fs::repository::RepositorySubject> {
        match self {
            Self::Repository(r) => Some(r),
            _ => None,
        }
    }
}

/// #1170 — what the operator pointed waybill at. An explicitly named
/// target is a statement of the document's subject, so it outranks any
/// main module discovered inside that target.
///
/// `Path` is a plain `--path` scan, where main-module detection IS the
/// right way to find the subject. `ExplicitImage` is `--image`, by ref
/// or by local archive path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScanTargetKind {
    /// A plain `--path` scan: main-module detection IS the right way
    /// to find the subject, so this is the default.
    #[default]
    Path,
    ExplicitImage,
    /// Milestone 1377 — `--nix-closure` resolved a closure. Set only once
    /// the closure exists: a degraded closure leaves the scan a `Path` scan.
    NixClosure,
}

/// Output of [`select_root`].
#[derive(Debug, Clone)]
pub struct RootSelectionResult {
    pub subject: ResolvedRootSubject,
    /// `None` when the count==1 fast path OR operator override fired.
    /// `Some(h)` when one of the five new ladder branches fired —
    /// drives the document-scope annotation per FR-006.
    pub heuristic: Option<RootSelectionHeuristic>,
    /// PURLs of every main-module-tagged component that did NOT win
    /// when the ladder fell through past at least one detected
    /// main-module. Drives the FR-007 warning. Empty when:
    /// (a) count==1 fast path fired (no loser),
    /// (b) override fired (no loser),
    /// (c) zero main-modules detected (nothing to lose).
    pub losers: Vec<Purl>,
    /// Spec 1695: the catalogers whose loss kept the root from being
    /// inferred. Non-empty only when a project was not a candidate because
    /// it does not contain what the scan lost, and the result is a
    /// fallback (the placeholder or the Maven coordinate).
    pub lost_catalogers: Vec<String>,
}

impl RootSelectionResult {
    /// The value of the root-selection record
    /// (`waybill:root-selection-heuristic`), or `None` when the document
    /// carries none: a root that was told, or inferred with nothing left
    /// over. One function for the three formats, so they cannot differ.
    pub fn record(&self) -> Option<serde_json::Value> {
        let h = self.heuristic?;
        if self.losers.is_empty() {
            return None;
        }
        let mut value = serde_json::json!({
            "heuristic": h.name(),
            "confidence": h.confidence(),
        });
        if !self.lost_catalogers.is_empty() {
            value["lost-catalogers"] = serde_json::json!(self.lost_catalogers);
        }
        Some(value)
    }
}

/// Public entry point implementing FR-002..FR-004 + FR-008 + FR-009.
///
/// Ladder order (topmost wins):
///
/// 1. **Operator override** ([`RootComponentOverride::is_active`]) →
///    `OperatorOverride` subject, no heuristic annotation. FR-008.
/// 2. **#1170 explicit scan target** ([`ScanTargetKind::ExplicitImage`])
///    → the target itself is the subject, heuristic =
///    `ExplicitScanTarget` (confidence 0.99), `losers` = every
///    main-module it outranked. Above the main-module branches because
///    naming `--image <ref>` IS naming the subject; only an explicit
///    `--root-name`/`--root-purl` (branch 1) beats it. Without this
///    rung an image reached the subject only through branch 8, so one
///    package in the rootfs silently won — `node:22-alpine` ingesting
///    as `pkg:npm/yarn@1.22.22`.
///
///    **Milestone 1377, its Nix analogue**: [`ScanTargetKind::NixClosure`]
///    with exactly one component tagged [`NIX_EVALUATED_PACKAGE_KEY`] →
///    `MainModule(idx)` of that component, heuristic =
///    `NixEvaluatedPackage` (confidence 0.99), `losers` = every other
///    main-module. With no tagged component the ladder continues.
/// 3. **Single main-module fast path** (exactly one main-module
///    component) → `MainModule(idx)`, no heuristic annotation
///    (preserves byte-identity per FR-009). This is the
///    pre-milestone-127 behavior, unchanged.
/// 4. **FR-002 repo-root tiebreaker** — exactly one main-module has
///    `waybill:is-workspace-root == true` → `MainModule(idx)`,
///    heuristic = `RepoRoot` (confidence 0.95).
/// 5. **FR-003 ecosystem-priority** — multiple main-modules have
///    `is_workspace_root == true`; pick by [`ECOSYSTEM_PRIORITY`] →
///    heuristic = `EcosystemPriority` (confidence 0.70).
/// 6. **FR-004 longest common path prefix** — zero main-modules have
///    `is_workspace_root == true`; LCP of all main-module manifest
///    paths matches exactly one → heuristic = `LongestCommonPrefix`
///    (confidence 0.80).
/// 7. **Maven `scan_target_coord` branch** — fall through with
///    `scan_target_coord.is_some()` → heuristic =
///    `MavenScanTargetCoord` (confidence 0.60).
/// 8. **Synthetic placeholder** — last resort
///    `pkg:generic/<target>@0.0.0` → heuristic =
///    `SyntheticPlaceholder` (confidence 0.30).
///
/// `losers` is populated for branches 5–8 with the PURLs of
/// main-modules NOT picked (FR-007 warning surface), and for branch 2
/// with every main-module the explicit target outranked. Empty for
/// branches 1, 3, and 4.
pub fn select_root(
    components: &[ResolvedComponent],
    root_override: &RootComponentOverride,
    scan_target_coord: Option<&ScanTargetCoord>,
    target_name: &str,
    target_version: &str,
    target_kind: ScanTargetKind,
    repository: Option<&crate::scan_fs::repository::RepositorySubject>,
) -> RootSelectionResult {
    let mut result = select_root_without_repository(components, root_override, scan_target_coord, target_name, target_version, target_kind);
    // Spec 1977 (#2053): the repository takes the placeholder's place, and
    // only that place, on a `--path` scan.
    if let (Some(repo), ResolvedRootSubject::SyntheticPlaceholder { .. }, ScanTargetKind::Path) =
        (repository, &result.subject, target_kind)
    {
        result.subject = ResolvedRootSubject::Repository(Box::new(repo.clone()));
        if result.heuristic == Some(RootSelectionHeuristic::SyntheticPlaceholder) {
            result.heuristic = Some(RootSelectionHeuristic::RepositoryCheckout);
        }
    }
    result
}

/// The ladder before spec 1977's repository rung.
fn select_root_without_repository(
    components: &[ResolvedComponent],
    root_override: &RootComponentOverride,
    scan_target_coord: Option<&ScanTargetCoord>,
    target_name: &str,
    target_version: &str,
    target_kind: ScanTargetKind,
) -> RootSelectionResult {
    // Ladder branch 1 — operator override.
    if root_override.is_active() {
        return RootSelectionResult {
            subject: ResolvedRootSubject::OperatorOverride,
            heuristic: None,
            losers: Vec::new(),
            lost_catalogers: Vec::new(),
        };
    }

    // Collect main-module-tagged components (indexed for stable refs).
    // Needed before the #1170 branch too, so the image can record what
    // it outranked rather than silently winning.
    let main_modules: Vec<usize> = components
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            c.extra_annotations
                .get(COMPONENT_ROLE_KEY)
                .and_then(|v| v.as_str())
                == Some(MAIN_MODULE_ROLE)
        })
        .map(|(i, _)| i)
        .collect();
    let main_modules = root_candidates(components, main_modules);

    // Ladder branch 2 (#1170) — an explicitly named image is the
    // subject. Emitted in the same `pkg:generic/<target>@<version>`
    // shape branch 8 uses, so the bytes match what a main-module-free
    // image already produced; what changes is that a main module can no
    // longer displace it, and the document now records the choice.
    if target_kind == ScanTargetKind::ExplicitImage {
        return RootSelectionResult {
            subject: ResolvedRootSubject::SyntheticPlaceholder {
                name: target_name.to_string(),
                version: target_version.to_string(),
            },
            heuristic: Some(RootSelectionHeuristic::ExplicitScanTarget),
            // Every main module it outranked, matching the
            // `losers` closure used by branches 3-7 below.
            losers: main_modules
                .iter()
                .copied()
                .map(|i| components[i].purl.clone())
                .collect(),
            lost_catalogers: Vec::new(),
        };
    }

    // Milestone 1377 (#1398) — the derivation the evaluated attribute built
    // is the subject, returned as the real component it already is rather
    // than a synthetic one: unlike an image, it has a name, a version and
    // an identity of its own. Exactly one tagged component is required. The
    // closure tags only `graph.root`, so more than one means something other
    // than this rung put the tag there, and guessing between them would be
    // the heuristic this rung exists to replace; the ladder below decides.
    if let Some(picked) = evaluated_nix_package(components, target_kind) {
        return RootSelectionResult {
            subject: ResolvedRootSubject::MainModule(picked),
            heuristic: Some(RootSelectionHeuristic::NixEvaluatedPackage),
            losers: main_modules
                .iter()
                .copied()
                .filter(|&i| i != picked)
                .map(|i| components[i].purl.clone())
                .collect(),
            lost_catalogers: Vec::new(),
        };
    }

    // Spec 1713 (FR-013): the release a TheRock manifest at the scan root
    // names. Told, like the workspace root below: the manifest describes
    // the whole tree, so a lost reader cannot make it the wrong subject.
    if let Some(picked) = therock_release(components) {
        return RootSelectionResult {
            subject: ResolvedRootSubject::MainModule(picked),
            heuristic: Some(RootSelectionHeuristic::TheRockRelease),
            losers: main_modules.iter().copied().filter(|&i| i != picked).map(|i| components[i].purl.clone()).collect(),
            lost_catalogers: Vec::new(),
        };
    }

    // Ladder branch 3 — count==1 fast path (byte-identity preserved).
    if target_kind == ScanTargetKind::Path {
        if let Some(picked) = workspace_root_at_scan_root(components) {
            return RootSelectionResult {
                subject: ResolvedRootSubject::MainModule(picked),
                heuristic: Some(RootSelectionHeuristic::WorkspaceRoot),
                losers: main_modules.iter().map(|&i| components[i].purl.clone()).collect(),
                lost_catalogers: Vec::new(),
            };
        }
    }

    // Spec 1695 (#1851) — every rule below infers the subject from which
    // projects the scan found, so each assumes the scan saw them all. The
    // rules run exactly as before; then, if the project they chose is one
    // `mark_uncontained` marked (it does not contain everything the scan
    // lost, so an unseen project may be its sibling or its parent), the
    // choice is withdrawn and the root is the fallback, with every project
    // listed as not chosen and the lost catalogers named. With no mark, or
    // a choice that is not marked, nothing changes.
    let inferred = infer_root(components, &main_modules, scan_target_coord, target_name, target_version);
    let ResolvedRootSubject::MainModule(picked) = inferred.subject else {
        return inferred;
    };
    let lost_catalogers = uncontained_losses(&components[picked]);
    if lost_catalogers.is_empty() {
        return inferred;
    }
    let losers: Vec<Purl> = main_modules.iter().map(|&i| components[i].purl.clone()).collect();
    if scan_target_coord.is_some() {
        RootSelectionResult {
            subject: ResolvedRootSubject::MavenCoord,
            heuristic: Some(RootSelectionHeuristic::MavenScanTargetCoord),
            losers,
            lost_catalogers,
        }
    } else {
        RootSelectionResult {
            subject: ResolvedRootSubject::SyntheticPlaceholder {
                name: target_name.to_string(),
                version: target_version.to_string(),
            },
            heuristic: Some(RootSelectionHeuristic::SyntheticPlaceholder),
            losers,
            lost_catalogers,
        }
    }
}

/// The rules of [`select_root`] that infer the subject from which projects
/// the scan found: the single-project rule, the repo-root,
/// ecosystem-priority and longest-common-prefix tiebreakers, and the
/// fallbacks.
fn infer_root(
    components: &[ResolvedComponent],
    main_modules: &[usize],
    scan_target_coord: Option<&ScanTargetCoord>,
    target_name: &str,
    target_version: &str,
) -> RootSelectionResult {
    if main_modules.len() == 1 {
        return RootSelectionResult {
            subject: ResolvedRootSubject::MainModule(main_modules[0]),
            heuristic: None,
            losers: Vec::new(),
            lost_catalogers: Vec::new(),
        };
    }

    // No main-modules detected — go straight to Maven coord or synthetic
    // placeholder, no losers (nothing to lose).
    if main_modules.is_empty() {
        return if scan_target_coord.is_some() {
            RootSelectionResult {
                subject: ResolvedRootSubject::MavenCoord,
                heuristic: Some(RootSelectionHeuristic::MavenScanTargetCoord),
                losers: Vec::new(),
                lost_catalogers: Vec::new(),
            }
        } else {
            RootSelectionResult {
                subject: ResolvedRootSubject::SyntheticPlaceholder {
                    name: target_name.to_string(),
                    version: target_version.to_string(),
                },
                heuristic: Some(RootSelectionHeuristic::SyntheticPlaceholder),
                losers: Vec::new(),
                lost_catalogers: Vec::new(),
            }
        };
    }

    // 2+ main-modules. Partition by is_workspace_root and try
    // each tiebreaker in order.
    let workspace_root_modules: Vec<usize> = main_modules
        .iter()
        .copied()
        .filter(|&i| is_workspace_root(&components[i]))
        .collect();

    // Helper: compute losers as all main-modules except the picked one.
    let losers = |picked: usize| -> Vec<Purl> {
        main_modules
            .iter()
            .copied()
            .filter(|&i| i != picked)
            .map(|i| components[i].purl.clone())
            .collect()
    };

    // Ladder branch 3 — FR-002 repo-root tiebreaker.
    if workspace_root_modules.len() == 1 {
        let picked = workspace_root_modules[0];
        return RootSelectionResult {
            subject: ResolvedRootSubject::MainModule(picked),
            heuristic: Some(RootSelectionHeuristic::RepoRoot),
            losers: losers(picked),
                lost_catalogers: Vec::new(),
        };
    }

    // Ladder branch 4 — FR-003 ecosystem-priority among workspace-root
    // main-modules.
    if workspace_root_modules.len() > 1 {
        if let Some(picked) = pick_by_ecosystem(&workspace_root_modules, components) {
            return RootSelectionResult {
                subject: ResolvedRootSubject::MainModule(picked),
                heuristic: Some(RootSelectionHeuristic::EcosystemPriority),
                losers: losers(picked),
                lost_catalogers: Vec::new(),
            };
        }
    }

    // Ladder branch 5 — FR-004 longest common path prefix among ALL
    // main-modules (only reached when workspace_root_modules is empty).
    if workspace_root_modules.is_empty() {
        if let Some(picked) = pick_by_lcp(main_modules, components) {
            return RootSelectionResult {
                subject: ResolvedRootSubject::MainModule(picked),
                heuristic: Some(RootSelectionHeuristic::LongestCommonPrefix),
                losers: losers(picked),
                lost_catalogers: Vec::new(),
            };
        }
    }

    // Ladder branches 6 + 7 — fall through. `losers` here includes
    // every main-module (none was picked), so FR-007 fires.
    let all_losers: Vec<Purl> = main_modules
        .iter()
        .copied()
        .map(|i| components[i].purl.clone())
        .collect();

    if scan_target_coord.is_some() {
        RootSelectionResult {
            subject: ResolvedRootSubject::MavenCoord,
            heuristic: Some(RootSelectionHeuristic::MavenScanTargetCoord),
            losers: all_losers,
            lost_catalogers: Vec::new(),
        }
    } else {
        RootSelectionResult {
            subject: ResolvedRootSubject::SyntheticPlaceholder {
                name: target_name.to_string(),
                version: target_version.to_string(),
            },
            heuristic: Some(RootSelectionHeuristic::SyntheticPlaceholder),
            losers: all_losers,
            lost_catalogers: Vec::new(),
        }
    }
}

/// Spec 1618 (#1616, research R2): of the main modules `main_modules`
/// indexes, those that compete for the root. CMake projects are main
/// modules, but compete only when no other ecosystem has one, so every
/// root, heuristic and loser list chosen without them is unchanged; and a
/// project under a test or example directory is never the subject. Every
/// other main module is a candidate, as before.
pub fn root_candidates(components: &[ResolvedComponent], main_modules: Vec<usize>) -> Vec<usize> {
    // Spec 2000 (#1585): a project inside a git submodule is vendored code,
    // never the subject of the tree that vendors it.
    let main_modules: Vec<usize> =
        main_modules.into_iter().filter(|&i| !components[i].extra_annotations.contains_key(IN_SUBMODULE_KEY)).collect();
    let is_cmake = |i: usize| crate::scan_fs::package_db::cmake::projects::is_cmake_project(&components[i]);
    let others = main_modules.iter().any(|&i| !is_cmake(i));
    main_modules
        .into_iter()
        .filter(|&i| !is_cmake(i) || (!others && components[i].lifecycle_scope.is_none()))
        .collect()
}

/// Spec 2000 (#1585): a main module whose directory is inside a declared git
/// submodule. Never emitted.
pub const IN_SUBMODULE_KEY: &str = "waybill:root-in-submodule";

/// Spec 2000 (#1585): mark each main module whose own directory
/// ([`own_directory`], as spec 1695 derives it) lies inside one of
/// `submodule_dirs` (absolute, canonical). [`root_candidates`] leaves marked
/// ones out.
pub(crate) fn mark_in_submodule(
    components: &mut [ResolvedComponent],
    submodule_dirs: &std::collections::BTreeMap<PathBuf, String>,
    scan_root: &std::path::Path,
    mode: crate::scan_fs::ScanMode,
) {
    use crate::scan_fs::declared_attach::relative;
    let canonical_root = std::fs::canonicalize(scan_root).unwrap_or_else(|_| scan_root.to_path_buf());
    let subs: Vec<PathBuf> = submodule_dirs
        .keys()
        .filter_map(|d| d.to_str().and_then(|s| relative(s, scan_root, &canonical_root)))
        .collect();
    for c in components.iter_mut() {
        c.extra_annotations.remove(IN_SUBMODULE_KEY);
        if subs.is_empty() || !is_main_module(c) {
            continue;
        }
        let roots = [scan_root.to_path_buf(), canonical_root.clone()];
        let Some(dir) = own_directory(c, &roots, mode) else { continue };
        if subs.iter().any(|s| !s.as_os_str().is_empty() && std::path::Path::new(&dir).starts_with(s)) {
            c.extra_annotations.insert(IN_SUBMODULE_KEY.to_string(), serde_json::Value::Bool(true));
        }
    }
}

/// Milestone 1377 — the index of the evaluated Nix package, when the
/// evaluated-package rung applies: a `NixClosure` scan with exactly one
/// component tagged [`NIX_EVALUATED_PACKAGE_KEY`]. One definition, read by
/// [`select_root`] and by the CycloneDX emitter's decision about which
/// component `metadata.component` replaces in `components[]`, so the two
/// cannot disagree. An operator override is checked by the caller.
pub fn evaluated_nix_package(
    components: &[ResolvedComponent],
    target_kind: ScanTargetKind,
) -> Option<usize> {
    if target_kind != ScanTargetKind::NixClosure {
        return None;
    }
    let mut tagged = components.iter().enumerate().filter(|(_, c)| {
        c.extra_annotations
            .get(NIX_EVALUATED_PACKAGE_KEY)
            .and_then(serde_json::Value::as_bool)
            == Some(true)
    });
    match (tagged.next(), tagged.next()) {
        (Some((picked, _)), None) => Some(picked),
        _ => None,
    }
}

/// Read the `waybill:is-workspace-root` annotation. Absent or
/// non-bool → `false` (degrades gracefully per FR-001 contract).
/// Spec 1543 R2 (#1601): the index of the one synthesized workspace root
/// whose manifest is at the scan root, if exactly one exists.
///
/// Source files are recorded relative to the scan root, so a manifest at
/// the root is one with no directory part. Measured before this rung, a uv
/// or bun workspace scanned at its root made a member the subject and
/// stranded the workspace root. Two at the root (say uv and bun) promote
/// neither; both are then root anchors (`scan_fs::workspace_root_anchors`).
/// Spec 1713: the one component a TheRock manifest at the scan root made.
fn therock_release(components: &[ResolvedComponent]) -> Option<usize> {
    let mut tagged = components.iter().enumerate().filter(|(_, c)| {
        c.extra_annotations.get(crate::scan_fs::package_db::therock::RELEASE_ROOT_KEY).and_then(|v| v.as_bool()) == Some(true)
    });
    match (tagged.next(), tagged.next()) {
        (Some((i, _)), None) => Some(i),
        _ => None,
    }
}

fn workspace_root_at_scan_root(components: &[ResolvedComponent]) -> Option<usize> {
    let mut at_root = components.iter().enumerate().filter(|(_, c)| {
        c.extra_annotations.get(COMPONENT_ROLE_KEY).and_then(|v| v.as_str()) == Some("workspace-root")
            && c.evidence.source_file_paths.first().is_some_and(|p| !p.contains(['/', '\\']))
    });
    match (at_root.next(), at_root.next()) {
        (Some((i, _)), None) => Some(i),
        _ => None,
    }
}

fn is_workspace_root(c: &ResolvedComponent) -> bool {
    c.extra_annotations
        .get(IS_WORKSPACE_ROOT_KEY)
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

/// FR-003 — pick by `ECOSYSTEM_PRIORITY`. Returns the FIRST main-module
/// (by `main_modules` slice order) whose PURL ecosystem matches the
/// earliest entry in `ECOSYSTEM_PRIORITY`. Returns `None` only when
/// the slice is empty (caller guarantees non-empty in practice).
fn pick_by_ecosystem(
    candidates: &[usize],
    components: &[ResolvedComponent],
) -> Option<usize> {
    for &priority_eco in ECOSYSTEM_PRIORITY {
        for &i in candidates {
            if components[i].purl.ecosystem() == priority_eco {
                return Some(i);
            }
        }
    }
    // Fall-back: pick first by slice order (deterministic).
    candidates.first().copied()
}

/// Spec 2000 (#1867): the one directory `waybill:workspace-member` records
/// for a component (a JSON array encoded as a string), `.` as the empty path.
fn own_workspace_dir(c: &ResolvedComponent) -> Option<PathBuf> {
    let raw = c.extra_annotations.get("waybill:workspace-member")?;
    let dirs: Vec<String> = match raw {
        serde_json::Value::String(s) => serde_json::from_str(s).ok()?,
        serde_json::Value::Array(a) => a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        _ => return None,
    };
    match dirs.as_slice() {
        [one] if one == "." => Some(PathBuf::new()),
        [one] => Some(PathBuf::from(one)),
        _ => None,
    }
}

/// FR-004 — pick by longest common path prefix of main-module manifest
/// paths. Returns `Some(idx)` when exactly one main-module's manifest
/// path equals the LCP. Returns `None` when zero or multiple
/// main-modules match — ladder falls through.
fn pick_by_lcp(
    main_modules: &[usize],
    components: &[ResolvedComponent],
) -> Option<usize> {
    if main_modules.len() < 2 {
        return main_modules.first().copied();
    }

    // Collect manifest paths (the first source_files entry per FR-001
    // contract — main-modules emit their defining manifest file there).
    // Ecosystems vary in where they record the path: Go reader uses
    // `evidence.source_file_paths`; workspace-synthesizer + Swift /
    // Kotlin / NuGet readers use the `waybill:source-files` annotation
    // (string OR array). Read both, prefer evidence.
    let manifest_paths: Vec<(usize, PathBuf)> = main_modules
        .iter()
        .filter_map(|&i| {
            let comp = &components[i];
            let from_evidence = comp.evidence.source_file_paths.first().cloned();
            let from_annotation = comp
                .extra_annotations
                .get("waybill:source-files")
                .and_then(|v| match v {
                    serde_json::Value::String(s) => Some(s.clone()),
                    serde_json::Value::Array(arr) => arr
                        .first()
                        .and_then(|x| x.as_str())
                        .map(|s| s.to_string()),
                    _ => None,
                });
            let first_src = from_evidence.or(from_annotation)?;
            Some((i, PathBuf::from(first_src)))
        })
        .collect();

    if manifest_paths.len() < main_modules.len() {
        // At least one main-module lacks the source-files annotation —
        // can't compute LCP deterministically. Fall through.
        return None;
    }

    // Spec 2000 (#1867): each project's directory as the scan derived it
    // (`waybill:workspace-member`, from `workspace_root::derive_workspace_root`,
    // which reads a manifest file and a directory marker alike), when every
    // candidate has exactly one. The parent of a pip, npm or maven project's
    // recorded path is its parent directory, not its own.
    let derived: Option<Vec<PathBuf>> = manifest_paths
        .iter()
        .map(|(i, _)| own_workspace_dir(&components[*i]))
        .collect();
    // Otherwise the manifest paths' PARENT directories (the manifest itself
    // is e.g. `/p/sub/go.mod`, the module's directory is `/p/sub/`).
    let dirs: Vec<PathBuf> = derived.unwrap_or_else(|| {
        manifest_paths
            .iter()
            .map(|(_, p)| p.parent().map(|d| d.to_path_buf()).unwrap_or_default())
            .collect()
    });

    let lcp = longest_common_path_prefix(&dirs);

    // Pick the main-module whose directory equals the LCP. If none or
    // multiple match, return None.
    let matches: Vec<usize> = manifest_paths
        .iter()
        .filter_map(|(i, _)| {
            let dir = dirs[manifest_paths.iter().position(|(j, _)| j == i)?].clone();
            if dir == lcp {
                Some(*i)
            } else {
                None
            }
        })
        .collect();

    if matches.len() == 1 {
        Some(matches[0])
    } else {
        None
    }
}

/// Compute the longest common path prefix across `paths`.
/// Component-wise comparison; returns the longest prefix all paths share.
fn longest_common_path_prefix(paths: &[PathBuf]) -> PathBuf {
    if paths.is_empty() {
        return PathBuf::new();
    }
    let mut prefix: Vec<std::ffi::OsString> =
        paths[0].components().map(|c| c.as_os_str().to_os_string()).collect();
    for p in &paths[1..] {
        let comps: Vec<std::ffi::OsString> =
            p.components().map(|c| c.as_os_str().to_os_string()).collect();
        let common_len = prefix
            .iter()
            .zip(comps.iter())
            .take_while(|(a, b)| a == b)
            .count();
        prefix.truncate(common_len);
    }
    let mut out = PathBuf::new();
    for c in &prefix {
        out.push(c);
    }
    out
}

/// Spec 1695 (#1851): on a main module that does not contain every project
/// the scan lost, the catalogers concerned (a sorted JSON array). Written by
/// [`mark_uncontained`], read by [`select_root`], never emitted.
pub const UNCONTAINED_LOSSES_KEY: &str = "waybill:root-uncontained-losses";

/// Spec 1695: a main module's own directory, when its recorded source file
/// does not locate it. The cargo reader sets it: a crate records its
/// workspace's `Cargo.lock`, which every member shares. The value is a
/// `path+file://<absolute directory>` marker. Never emitted.
pub const MANIFEST_DIR_KEY: &str = "waybill:manifest-dir";

/// Whether [`mark_uncontained`] marked this component: it is a main module
/// that no rule may infer as the subject of this scan.
pub(crate) fn is_uncontained(c: &ResolvedComponent) -> bool {
    !uncontained_losses(c).is_empty()
}

fn uncontained_losses(c: &ResolvedComponent) -> Vec<String> {
    c.extra_annotations
        .get(UNCONTAINED_LOSSES_KEY)
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// A main module's own directory, relative to the scan root and
/// `/`-separated; `""` is the scan root. `None` when what its reader
/// recorded does not locate it. Spec 1973: the owner index's function
/// (`declared_attach::project_dir`), so containment and file ownership
/// agree on where a project is.
pub(crate) fn own_directory(
    c: &ResolvedComponent,
    scan_roots: &[PathBuf],
    mode: crate::scan_fs::ScanMode,
) -> Option<String> {
    let roots: Vec<&std::path::Path> = scan_roots.iter().map(PathBuf::as_path).collect();
    crate::scan_fs::declared_attach::project_dir(c, &roots, mode)
}

/// Where the project a lost-reader record stands for is: `Some(dir)` for a
/// known gap that names a file (for `<archive>!/<member>`, the archive's
/// directory), `None` for anywhere in the scanned tree.
fn unseen_project(failure: &crate::scan_fs::catalog::failures::CatalogFailure) -> Option<Option<String>> {
    use crate::scan_fs::catalog::failures::Loss;
    match Loss::of(failure.reason) {
        // The reader ran and its results are in the document; spec 1994: a
        // part of an input it read is not a project unseen.
        Loss::InputUnavailable | Loss::Partial => None,
        // Spec 1703: the operator chose not to look. The root is inferred
        // from what ran, as for a tree without those projects.
        Loss::Chosen | Loss::InputChosen => None,
        // Spec 2004 (#2040): the skip set chose not to look, as an operator
        // does; nothing a reader read is missing.
        Loss::Skipped => None,
        // What was lost is not known, so neither is where.
        Loss::Failure => Some(None),
        Loss::KnownGap => Some(failure.file.as_deref().map(|file| {
            let outer = file.split("!/").next().unwrap_or(file);
            match outer.rsplit_once('/') {
                Some((dir, _)) => dir.to_string(),
                None => String::new(),
            }
        })),
    }
}

/// Whether the directory `dir` is `target` or an ancestor of it. The scan
/// root (`""`) contains everything.
fn contains(dir: &str, target: &str) -> bool {
    dir.is_empty() || target == dir || target.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'))
}

/// Spec 1695 (#1851): marks every main module that does not contain all the
/// projects this scan lost, so that no rule infers it as the subject.
///
/// Each record of a lost cataloger stands for one unseen project
/// (`contracts/root-selection.md`): at its file's directory for a known gap,
/// anywhere for a failure, nowhere for a cataloger that ran without an
/// input. A main module contains an unseen project when its own directory
/// is that directory or above it; only one at the scan root contains
/// "anywhere"; one whose directory is not known contains nothing.
///
/// Recomputed from scratch on every call, so it can run again after the
/// component list or the records change.
pub(crate) fn mark_uncontained(
    components: &mut [ResolvedComponent],
    failures: &[crate::scan_fs::catalog::failures::CatalogFailure],
    scan_root: &std::path::Path,
    mode: crate::scan_fs::ScanMode,
) {
    let mut scan_roots = vec![scan_root.to_path_buf()];
    if let Ok(real) = std::fs::canonicalize(scan_root) {
        if real != scan_root {
            scan_roots.push(real);
        }
    }
    let unseen: Vec<(&str, Option<String>)> =
        failures.iter().filter_map(|f| unseen_project(f).map(|at| (f.cataloger, at))).collect();
    for c in components.iter_mut() {
        c.extra_annotations.remove(UNCONTAINED_LOSSES_KEY);
        if unseen.is_empty() || !is_main_module(c) {
            continue;
        }
        let own = own_directory(c, &scan_roots, mode);
        let outside: std::collections::BTreeSet<&str> = unseen
            .iter()
            .filter(|(_, at)| match (&own, at) {
                (None, _) => true,
                (Some(dir), None) => !dir.is_empty(),
                (Some(dir), Some(target)) => !contains(dir, target),
            })
            .map(|(cataloger, _)| *cataloger)
            .collect();
        if !outside.is_empty() {
            c.extra_annotations.insert(UNCONTAINED_LOSSES_KEY.to_string(), serde_json::json!(outside));
        }
    }
}

/// Annotation keys that drive internal selection logic and MUST NOT
/// appear in serialized SBOM output. Filtered at every per-format
/// `extra_annotations` iteration site (CDX builder, SPDX 2.3 + 3
/// annotations). Spec 1955: they are the keys the component key list
/// (`waybill_common::types::annotation_keys`) marks internal, the same list
/// that refuses them at deserialisation; each module that writes one keeps
/// its own constant, and a test holds the constants to the list.
pub fn is_internal_emission_key(key: &str) -> bool {
    use waybill_common::types::annotation_keys::{key_kind, KeyKind};
    key_kind(key) == Some(KeyKind::Internal)
}

/// Milestone 145 US3 (FR-009 + research §C/§C.1): annotation keys that
/// are emitted from a field-derived source (typically
/// `c.evidence.*`) and MUST NOT be re-emitted from the
/// `extra_annotations` bag — doing so produces double-emission +
/// per-emitter value-drift like the 2026-06-26 audit flagged for
/// `waybill:source-files` on Maven nested-JAR components.
///
/// Defense-in-depth: callers that intend to carry per-reader source
/// provenance MUST use a DISTINCT annotation key (e.g.,
/// `waybill:<reader>-source-url`) to avoid colliding with the
/// field-derived emission.
pub fn is_field_owned_annotation_key(key: &str) -> bool {
    matches!(key, "waybill:source-files")
}

// ============================================================
// Milestone 149: apply_main_module_drop_or_demote
// ============================================================

/// Annotation key signalling that a `library`-typed component in
/// `components[]` was preserved from the manifest-derived main-module
/// after a milestone-077 root-override (`--root-name` / `--root-version`
/// / `--root-purl`) AND the milestone-149 `--preserve-manifest-main-module`
/// opt-in flag was set. Constitution Principle V parity-bridging:
/// CDX 1.6 `component.type = "library"` describes the role but not the
/// demote provenance; SPDX 2.3 + SPDX 3 likewise lack a native carrier.
/// See `docs/reference/sbom-format-mapping.md` C102 for the audit.
pub(crate) const DEMOTED_FROM_MAIN_MODULE_KEY: &str = "waybill:demoted-from-main-module";

/// Return shape for [`apply_main_module_drop_or_demote`].
///
/// `effective_components` is the filtered/transformed Vec the emitter
/// iterates to build wire-side `components[]` / `packages[]` /
/// `software_Package` elements.
///
/// `retained_main_module_purls` collects the PURLs of every main-module
/// entry retained under an active override. Milestone 860 (#863)
/// inverted this set's meaning: it used to name entries whose outbound
/// edges were removed and re-anchored onto the override root; it now
/// names the components the root must declare a dependency ON. The
/// entries keep their own outbound edges.
pub(crate) struct DropOrDemoteResult {
    pub effective_components: Vec<ResolvedComponent>,
    pub retained_main_module_purls: Vec<String>,
    /// #1626: the PURL of the main module FR-011 dropped because the
    /// override names its own coordinate. The module IS the subject, so
    /// its edges belong to the root: every consumer re-keys this PURL onto
    /// the root's ref (`graph_completeness::anchor_retained_mainmod_edges`,
    /// SPDX 2.3's `purl_aliases`, the CycloneDX VEX index).
    pub subject_alias: Option<String>,
}

/// Milestone 149: consolidate the duplicated main-module-drop logic
/// from three emitter sites (`cyclonedx/builder.rs:325-347`,
/// `spdx/document.rs:262-282`, `spdx/v3_document.rs:57-75`) into a
/// single shared helper, AND add the milestone-149 preserve-as-library-
/// demote branch gated on `preserve_main_module`.
///
/// Three behavior paths:
///
/// 1. **Override INACTIVE** — passthrough; returns a clone of `components`
///    with empty `redirected_main_module_purls`. Byte-identical to
///    pre-149 for scans without override flags (SC-003 regression guard).
///
/// 2. **Override ACTIVE + preserve OFF** — milestone-077 clean-replacement.
///    Filters out main-module entries from the returned Vec; populates
///    `redirected_main_module_purls` with their PURLs for downstream
///    relationship re-anchoring (milestone-084 logic). Byte-identical to
///    pre-149 default behavior (SC-002 regression guard).
///
/// 3. **Override ACTIVE + preserve ON** — milestone 149 NEW. For each
///    main-module entry: KEEP in the returned Vec after applying the
///    demote transformation (remove the `waybill:component-role:
///    main-module` annotation so downstream type-derivation produces
///    `type: "library"`; add `waybill:demoted-from-main-module: "true"`
///    annotation per Constitution Principle V parity-bridging); ADD
///    PURL to `redirected_main_module_purls` so relationship re-anchoring
///    still fires per US1 clarification Option A.
///
/// Multi-main-module scans (per milestone 127 — Cargo workspace,
/// polyglot) where N>1 components carry the main-module role tag fall
/// through to the drop path even when `preserve_main_module` is true,
/// because there's no SINGLE manifest-derived main-module to demote.
/// An INFO-level diagnostic surfaces the no-op per spec FR-013 +
/// Edge Case 4.
///
/// Edge Case 1: `preserve_main_module` set WITHOUT an active override
/// is a silent no-op with an INFO-level diagnostic. Path 1 fires.
///
/// Pure function over its inputs. No side effects beyond the
/// `tracing::info!` diagnostics.
pub(crate) fn apply_main_module_drop_or_demote(
    components: &[ResolvedComponent],
    root_override: &RootComponentOverride,
) -> DropOrDemoteResult {
    let override_active = root_override.is_active();

    // Path 1: override INACTIVE → passthrough.
    if !override_active {
        return DropOrDemoteResult {
            effective_components: components.to_vec(),
            retained_main_module_purls: Vec::new(),
            subject_alias: None,
        };
    }

    // Milestone 860 (#863): retain and demote at EVERY N.
    //
    // Milestones 077 and 149 both assumed a single main module. m077
    // dropped it so the document would not carry two roots; m149 added
    // an opt-in demote and explicitly declined N>1, falling through to
    // the drop path "because there's no SINGLE manifest-derived
    // main-module to demote". On a workspace that reasoning deletes the
    // whole inventory: 16 of 61 components on maven-guice, 10 of 68 on
    // rust-ripgrep, 4 of 109 on python-flask — including
    // `pkg:pypi/flask@3.1.2`, i.e. Flask itself. The dependency edges
    // pointing at those components were not removed with them, leaving
    // fourteen references across two targets resolving to nothing.
    //
    // "There is no single module to promote" is a statement about root
    // SELECTION. It does not follow that the modules should be deleted:
    // the operator named the subject, which is a different question from
    // what the inventory contains.
    // FR-011: the operator may name a root whose identity collides with
    // a module's. Reachable because waybill mints `pkg:generic/` main
    // modules for some ecosystems (pip apps, npm CLI tools) — the same
    // namespace `--root-name` uses. The subject wins: the module is not
    // emitted separately, so no two components assert one coordinate.
    // #1626: the resolved name and version, so `--root-purl`, which sets
    // them only through the PURL, is compared too.
    let subject_purl: Option<String> =
        match (root_override.resolved_name(), root_override.resolved_version()) {
            (Some(n), Some(v)) => root_override.build_subject_purl(n, v),
            _ => None,
        };
    let mut subject_alias: Option<String> = None;

    let mut effective = Vec::with_capacity(components.len());
    let mut retained = Vec::new();
    for c in components {
        if is_main_module(c) {
            if subject_purl.as_deref() == Some(c.purl.as_str()) {
                tracing::info!(
                    purl = %c.purl,
                    "override names this module's own coordinate; it IS the subject, not a separate component (FR-011)",
                );
                subject_alias = Some(c.purl.as_str().to_string());
                continue;
            }
            // Demote in place. Removing the role tag flips downstream
            // type-derivation to `library` automatically.
            //
            // The entry KEEPS its outbound edges. This reverses the
            // milestone-149 US1 Option A decision (recorded 2026-06-29),
            // which re-anchored them onto the override root. Absorbing
            // every module's edges onto one root flattens the workspace
            // layer that the modules exist to express — tolerable for a
            // single module, wrong for sixteen. Do not restore it
            // without re-reading specs/860-multi-main-module-override.
            retained.push(c.purl.as_str().to_string());
            let mut demoted = c.clone();
            demoted.extra_annotations.remove(COMPONENT_ROLE_KEY);
            demoted.extra_annotations.insert(
                DEMOTED_FROM_MAIN_MODULE_KEY.to_string(),
                serde_json::Value::String("true".to_string()),
            );
            effective.push(demoted);
        } else {
            effective.push(c.clone());
        }
    }

    // Principle X: one operator-visible line stating what happened,
    // replacing the milestone-149 FR-013 no-op notice that this change
    // makes obsolete.
    if !retained.is_empty() {
        tracing::info!(
            count = retained.len(),
            "override is set; retaining {} manifest-derived main-module component(s) as libraries, anchored to the override root (milestone 860 / issue #863)",
            retained.len(),
        );
    }

    DropOrDemoteResult {
        effective_components: effective,
        retained_main_module_purls: retained,
        subject_alias,
    }
}

#[inline]
pub(crate) fn is_main_module(c: &ResolvedComponent) -> bool {
    c.extra_annotations
        .get(COMPONENT_ROLE_KEY)
        .and_then(|v| v.as_str())
        == Some(MAIN_MODULE_ROLE)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::resolution::{
        LifecycleScope, ResolutionEvidence, ResolutionTechnique, ResolvedComponent,
    };
    use waybill_common::types::purl::Purl;
    use std::collections::BTreeMap;

    /// Milestone 145 US3 (FR-009): the field-owned-key helper protects
    /// `waybill:source-files` from double-emission. New field-owned
    /// keys can be added by extending the `matches!` arm; the test
    /// guards the contract.
    #[test]
    fn is_field_owned_annotation_key_md145() {
        assert!(is_field_owned_annotation_key("waybill:source-files"));
        // Unrelated keys MUST NOT be filtered (they're emitted from
        // extra_annotations as the only source).
        assert!(!is_field_owned_annotation_key("waybill:source-files-nested-url"));
        assert!(!is_field_owned_annotation_key("waybill:lifecycle-scope"));
        assert!(!is_field_owned_annotation_key("waybill:cpe-candidates"));
        assert!(!is_field_owned_annotation_key("waybill:file-paths"));
    }

    /// Milestone 201 (FR-007, closes #587): the m201 positive-identifier
    /// annotation `waybill:is-cargo-workspace-toplevel` MUST be internal-
    /// emission-only (filtered from CDX/SPDX output), matching the
    /// existing treatment of `waybill:is-workspace-root`.
    #[test]
    fn is_internal_emission_key_filters_workspace_toplevel_annotation_m201() {
        assert!(is_internal_emission_key("waybill:is-cargo-workspace-toplevel"));
        assert!(is_internal_emission_key(IS_WORKSPACE_ROOT_KEY));
        // Guardrail: filter must not over-broaden.
        assert!(!is_internal_emission_key("waybill:some-other-annotation"));
        assert!(!is_internal_emission_key("waybill:lifecycle-scope"));
        // Spec 1715.
        assert!(is_internal_emission_key("waybill:names-files"));
        assert!(is_internal_emission_key("waybill:compiled-source-dirs"));
    }

    /// Spec 1491 (T018): the operator-CPE marker is internal. The CPE's
    /// source is emitted natively and C212 carries the rest, so the marker
    /// never reaches a document; C212 itself still does.
    #[test]
    fn is_internal_emission_key_filters_the_operator_cpe_marker_s1491() {
        assert!(is_internal_emission_key(crate::generate::cpe_source::ANN_OPERATOR_CPE));
        assert!(!is_internal_emission_key("waybill:cpe-provenance"));
    }

    /// Spec 1955 (T013): the keys this filter named before it read the
    /// component key list. Each is internal on the list, so the filter
    /// withholds at least what it did; the list adds only keys the passes
    /// that read them remove before emission.
    const OLD_INTERNAL: &[&str] = &[
        IS_WORKSPACE_ROOT_KEY,
        "waybill:is-cargo-workspace-toplevel",
        crate::scan_fs::package_db::nix::ROOT_INPUT_KEY,
        crate::scan_fs::package_db::pip::uv_lock::ARTIFACT_URL_KEY,
        crate::scan_fs::package_db::therock::join::SOURCE_VCS_KEY,
        crate::scan_fs::binary::test_runner::EVIDENCE_KEY,
        NIX_EVALUATED_PACKAGE_KEY,
        crate::generate::bsi::DEPLOYABLE_ARTIFACT_KEY,
        crate::generate::bsi::INTERPRETED_KEY,
        crate::scan_fs::package_db::therock::RELEASE_ROOT_KEY,
        crate::scan_fs::package_db::licence_files::LICENCE_SOURCES_KEY,
        crate::scan_fs::package_db::installed_lib::vendored::VENDORING_PROJECT_KEY,
        crate::scan_fs::package_db::nix::closure::identifiers::ANN_CURATED_CPE,
        crate::generate::cpe_source::ANN_OPERATOR_CPE,
        crate::scan_fs::package_db::nix::closure::emit::ANN_BACKPORT_IDENTITY,
        crate::scan_fs::binary::file_names::NAMES_FILES_KEY,
        crate::scan_fs::binary::file_names::COMPILED_SOURCE_DIRS_KEY,
        UNCONTAINED_LOSSES_KEY,
        MANIFEST_DIR_KEY,
    ];

    #[test]
    fn s1955_the_internal_filter_reads_the_list() {
        use waybill_common::types::annotation_keys::{key_kind, KeyKind, COMPONENT_KEYS};
        for key in OLD_INTERNAL {
            assert_eq!(key_kind(key), Some(KeyKind::Internal), "{key}");
        }
        let added: Vec<&str> = COMPONENT_KEYS
            .iter()
            .filter(|(k, kind)| *kind == KeyKind::Internal && !OLD_INTERNAL.contains(k))
            .map(|(k, _)| *k)
            .collect();
        // Spec 1966 added `waybill:symbol-evidence` (CycloneDX's identity
        // method reads it; no emitter writes it). Spec 1972 added the Go
        // reader's `// indirect` marker and the flake reader's referenced-
        // node marker, both read only by the orphan classifier. Spec 1976
        // added the cargo reader's dependency kinds (read by the edge loop)
        // and its proc-macro mark (read by the scope derivation). Spec 1986
        // added the mark of a component whose dependency list was not read
        // (read by `compositions` and the completeness classifier). Spec 1988
        // added a crate's manifest authors (read by the three writers' author
        // fields, A5). Spec 1990 added what `cargo metadata` told the cargo
        // reader (read by the scope derivation, to record it in C345). Spec
        // 2000 added the mark of a main module inside a git submodule (read
        // by `root_candidates`). Spec 2006 added what the deb, opkg and pypi
        // readers tell the edge loop: provided names, dpkg's alternative
        // groups and marker-gated requirements.
        assert_eq!(
            added,
            vec![
                "waybill:cargo-dependency-kinds",
                "waybill:cargo-metadata-facts",
                "waybill:cargo-proc-macro",
                "waybill:dependencies-unread",
                "waybill:depends-alternatives",
                "waybill:depends-pending",
                "waybill:go-indirect-require",
                "waybill:manifest-authors",
                "waybill:marker-gated-depends",
                "waybill:nested-licenses",
                "waybill:nix-lock-referenced",
                "waybill:package-provides",
                "waybill:root-in-submodule",
                "waybill:symbol-evidence",
            ]
        );
        for (key, kind) in COMPONENT_KEYS {
            assert_eq!(is_internal_emission_key(key), *kind == KeyKind::Internal, "{key}");
        }
        assert!(!is_internal_emission_key("acme_corp_owner"));
    }

    fn make_main_module(
        purl_str: &str,
        manifest_path: &str,
        is_workspace_root_flag: bool,
    ) -> ResolvedComponent {
        let purl = Purl::new(purl_str).expect("valid purl");
        let mut extra_annotations: BTreeMap<String, serde_json::Value> =
            BTreeMap::new();
        extra_annotations.insert(
            COMPONENT_ROLE_KEY.to_string(),
            serde_json::Value::String(MAIN_MODULE_ROLE.to_string()),
        );
        extra_annotations.insert(
            IS_WORKSPACE_ROOT_KEY.to_string(),
            serde_json::Value::Bool(is_workspace_root_flag),
        );
        extra_annotations.insert(
            "waybill:source-files".to_string(),
            serde_json::Value::Array(vec![serde_json::Value::String(
                manifest_path.to_string(),
            )]),
        );
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            name: purl.name().to_string(),
            version: purl.version().unwrap_or("0.0.0").to_string(),
            purl,
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 0.85,
                source_connection_ids: vec![],
                source_file_paths: vec![],
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: Vec::new(),
            hashes: vec![],
            supplier: None,
            cpes: vec![],
            advisories: vec![],
            occurrences: vec![],
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            sbom_tier: None,
            buildinfo_status: None,
            evidence_kind: None,
            binary_class: None,
            binary_stripped: None,
            linkage_kind: None,
            detected_go: None,
            confidence: None,
            binary_packed: None,
            npm_role: None,
            raw_version: None,
            parent_purl: None,
            co_owned_by: None,
            shade_relocation: None,
            external_references: Vec::new(),
            extra_annotations,
            binary_role: None,
        }
    }

    fn no_override() -> RootComponentOverride {
        RootComponentOverride::default()
    }

    #[test]
    fn single_main_module_fast_path_no_heuristic_no_losers() {
        let comps = vec![make_main_module(
            "pkg:golang/example.com/single@v1.0.0",
            "/p/go.mod",
            true,
        )];
        let result = select_root_without_repository(
            &comps,
            &no_override(),
            None,
            "target",
            "0.0.0",
            ScanTargetKind::Path,
        );
        assert!(matches!(result.subject, ResolvedRootSubject::MainModule(0)));
        assert!(result.heuristic.is_none());
        assert!(result.losers.is_empty());
    }

    #[test]
    fn override_always_wins_no_heuristic() {
        let comps = vec![
            make_main_module("pkg:golang/example.com/a@v1.0.0", "/p/a/go.mod", false),
            make_main_module("pkg:golang/example.com/b@v1.0.0", "/p/b/go.mod", false),
        ];
        let over = RootComponentOverride {
            name: Some("overridden".to_string()),
            ..Default::default()
        };
        let result = select_root_without_repository(
            &comps,
            &over,
            None,
            "target",
            "0.0.0",
            ScanTargetKind::Path,
        );
        assert!(matches!(result.subject, ResolvedRootSubject::OperatorOverride));
        assert!(result.heuristic.is_none());
        assert!(result.losers.is_empty());
    }

    #[test]
    fn repo_root_tiebreaker_picks_unique_workspace_root_module() {
        let comps = vec![
            make_main_module("pkg:golang/example.com/root@v1.0.0", "/p/go.mod", true),
            make_main_module(
                "pkg:golang/example.com/sub/a@v1.0.0",
                "/p/sub/a/go.mod",
                false,
            ),
            make_main_module(
                "pkg:golang/example.com/sub/b@v1.0.0",
                "/p/sub/b/go.mod",
                false,
            ),
        ];
        let result = select_root_without_repository(
            &comps,
            &no_override(),
            None,
            "target",
            "0.0.0",
            ScanTargetKind::Path,
        );
        assert!(matches!(result.subject, ResolvedRootSubject::MainModule(0)));
        assert_eq!(result.heuristic, Some(RootSelectionHeuristic::RepoRoot));
        assert_eq!(result.losers.len(), 2);
    }

    #[test]
    fn ecosystem_priority_picks_golang_over_maven_at_repo_root() {
        let comps = vec![
            make_main_module(
                "pkg:maven/example.com/java@1.0",
                "/p/pom.xml",
                true,
            ),
            make_main_module("pkg:golang/example.com/go@v1.0", "/p/go.mod", true),
            make_main_module(
                "pkg:npm/example.com/ui@1.0",
                "/p/package.json",
                true,
            ),
        ];
        let result = select_root_without_repository(
            &comps,
            &no_override(),
            None,
            "target",
            "0.0.0",
            ScanTargetKind::Path,
        );
        assert!(matches!(result.subject, ResolvedRootSubject::MainModule(1)));
        assert_eq!(
            result.heuristic,
            Some(RootSelectionHeuristic::EcosystemPriority)
        );
        assert_eq!(result.losers.len(), 2);
    }

    #[test]
    fn lcp_picks_unique_module_when_no_workspace_root() {
        // /p/services/api/go.mod and /p/services/api/sub/go.mod —
        // LCP is /p/services/api/; the first matches it exactly.
        let comps = vec![
            make_main_module(
                "pkg:golang/example.com/api@v1.0",
                "/p/services/api/go.mod",
                false,
            ),
            make_main_module(
                "pkg:golang/example.com/api/sub@v1.0",
                "/p/services/api/sub/go.mod",
                false,
            ),
        ];
        let result = select_root_without_repository(
            &comps,
            &no_override(),
            None,
            "target",
            "0.0.0",
            ScanTargetKind::Path,
        );
        assert!(matches!(result.subject, ResolvedRootSubject::MainModule(0)));
        assert_eq!(
            result.heuristic,
            Some(RootSelectionHeuristic::LongestCommonPrefix)
        );
    }

    #[test]
    fn lcp_no_winner_falls_through_to_synthetic_placeholder() {
        // /p/services/api/go.mod and /p/services/worker/go.mod —
        // LCP is /p/services/, which neither manifest's parent equals.
        let comps = vec![
            make_main_module(
                "pkg:golang/example.com/api@v1.0",
                "/p/services/api/go.mod",
                false,
            ),
            make_main_module(
                "pkg:golang/example.com/worker@v1.0",
                "/p/services/worker/go.mod",
                false,
            ),
        ];
        let result = select_root_without_repository(
            &comps,
            &no_override(),
            None,
            "target",
            "0.0.0",
            ScanTargetKind::Path,
        );
        match result.subject {
            ResolvedRootSubject::SyntheticPlaceholder { ref name, .. } => {
                assert_eq!(name, "target");
            }
            other => panic!("expected SyntheticPlaceholder, got {other:?}"),
        }
        assert_eq!(
            result.heuristic,
            Some(RootSelectionHeuristic::SyntheticPlaceholder)
        );
        assert_eq!(result.losers.len(), 2);
    }

    #[test]
    fn no_main_modules_with_maven_coord_picks_maven() {
        let comps: Vec<ResolvedComponent> = Vec::new();
        let coord = ScanTargetCoord {
            group: "com.ex".to_string(),
            artifact: "art".to_string(),
            version: "1.0".to_string(),
        };
        let result = select_root_without_repository(
            &comps,
            &no_override(),
            Some(&coord),
            "target",
            "0.0.0",
            ScanTargetKind::Path,
        );
        assert!(matches!(result.subject, ResolvedRootSubject::MavenCoord));
        assert_eq!(
            result.heuristic,
            Some(RootSelectionHeuristic::MavenScanTargetCoord)
        );
        // No losers — no main-modules existed.
        assert!(result.losers.is_empty());
    }

    #[test]
    fn confidence_values_match_data_model() {
        assert_eq!(RootSelectionHeuristic::RepoRoot.confidence(), 0.95);
        assert_eq!(
            RootSelectionHeuristic::LongestCommonPrefix.confidence(),
            0.80
        );
        assert_eq!(
            RootSelectionHeuristic::EcosystemPriority.confidence(),
            0.70
        );
        assert_eq!(
            RootSelectionHeuristic::MavenScanTargetCoord.confidence(),
            0.60
        );
        assert_eq!(
            RootSelectionHeuristic::SyntheticPlaceholder.confidence(),
            0.30
        );
    }

    #[test]
    fn heuristic_names_match_contract() {
        assert_eq!(RootSelectionHeuristic::RepoRoot.name(), "repo-root-main-module");
        assert_eq!(
            RootSelectionHeuristic::EcosystemPriority.name(),
            "ecosystem-priority"
        );
        assert_eq!(
            RootSelectionHeuristic::LongestCommonPrefix.name(),
            "longest-common-prefix"
        );
        assert_eq!(
            RootSelectionHeuristic::MavenScanTargetCoord.name(),
            "maven-scan-target-coord"
        );
        assert_eq!(
            RootSelectionHeuristic::SyntheticPlaceholder.name(),
            "synthetic-placeholder"
        );
    }

    // ============================================================
    // Milestone 1377: the evaluated Nix package is the subject
    // ============================================================

    /// A closure component carrying the evaluated-package tag.
    fn make_evaluated(purl_str: &str) -> ResolvedComponent {
        let mut c = make_library(purl_str);
        c.extra_annotations.insert(
            NIX_EVALUATED_PACKAGE_KEY.to_string(),
            serde_json::Value::Bool(true),
        );
        c
    }

    fn select(components: &[ResolvedComponent], kind: ScanTargetKind) -> RootSelectionResult {
        select_root_without_repository(components, &no_override(), None, "flake", "0.0.0", kind)
    }

    /// T006 — the rung: the tagged component wins over every main-module,
    /// and every main-module it outranked is recorded.
    #[test]
    fn m1377_the_evaluated_package_is_the_subject_and_records_its_losers() {
        let components = vec![
            make_main_module("pkg:hackage/waybill-fixture-a@0.1", "/p/a.cabal", true),
            make_library("pkg:generic/waybill-fixture-lib@1.0"),
            make_evaluated("pkg:generic/waybill-fixture-app@2.1"),
            make_main_module("pkg:cargo/waybill-fixture-b@0.2", "/p/b/Cargo.toml", false),
        ];
        let r = select(&components, ScanTargetKind::NixClosure);
        assert!(matches!(r.subject, ResolvedRootSubject::MainModule(2)), "{:?}", r.subject);
        assert_eq!(r.heuristic, Some(RootSelectionHeuristic::NixEvaluatedPackage));
        let losers: Vec<&str> = r.losers.iter().map(|p| p.as_str()).collect();
        assert_eq!(
            losers,
            vec!["pkg:hackage/waybill-fixture-a@0.1", "pkg:cargo/waybill-fixture-b@0.2"]
        );
    }

    /// T006 — the moat shape: the evaluated package IS a main-module. It is
    /// the subject by this rung, and it is not its own loser.
    #[test]
    fn m1377_an_evaluated_main_module_is_not_its_own_loser() {
        let mut moat = make_main_module("pkg:hackage/waybill-fixture-a@0.1", "/p/a.cabal", true);
        moat.extra_annotations.insert(
            NIX_EVALUATED_PACKAGE_KEY.to_string(),
            serde_json::Value::Bool(true),
        );
        let other = make_main_module("pkg:generic/waybill-fixture-flake@0.0.0", "/p/flake.nix", true);
        let r = select(&[other, moat], ScanTargetKind::NixClosure);
        assert!(matches!(r.subject, ResolvedRootSubject::MainModule(1)), "{:?}", r.subject);
        assert_eq!(r.heuristic, Some(RootSelectionHeuristic::NixEvaluatedPackage));
        let losers: Vec<&str> = r.losers.iter().map(|p| p.as_str()).collect();
        assert_eq!(losers, vec!["pkg:generic/waybill-fixture-flake@0.0.0"]);
    }

    /// T006 — FR-001: only an operator override outranks the evaluated package.
    #[test]
    fn m1377_an_operator_override_still_wins() {
        let components = vec![make_evaluated("pkg:generic/waybill-fixture-app@2.1")];
        let over = active_override();
        let r = select_root_without_repository(&components, &over, None, "flake", "0.0.0", ScanTargetKind::NixClosure);
        assert!(matches!(r.subject, ResolvedRootSubject::OperatorOverride));
        assert_eq!(r.heuristic, None);
        assert!(r.losers.is_empty());
    }

    /// T006 — with no tagged component (a degraded closure), and with two
    /// (which nothing produces, so it is refused rather than guessed), the
    /// ladder below is exactly today's.
    #[test]
    fn m1377_without_exactly_one_tagged_component_the_ladder_is_unchanged() {
        let cases: Vec<Vec<ResolvedComponent>> = vec![
            vec![],
            vec![make_library("pkg:generic/waybill-fixture-lib@1.0")],
            vec![make_main_module("pkg:hackage/waybill-fixture-a@0.1", "/p/a.cabal", true)],
            vec![
                make_main_module("pkg:hackage/waybill-fixture-a@0.1", "/p/a.cabal", true),
                make_main_module("pkg:cargo/waybill-fixture-b@0.2", "/p/b/Cargo.toml", false),
            ],
            vec![
                make_evaluated("pkg:generic/waybill-fixture-app@2.1"),
                make_evaluated("pkg:generic/waybill-fixture-app2@2.2"),
            ],
        ];
        for components in cases {
            let path = select(&components, ScanTargetKind::Path);
            let nix = select(&components, ScanTargetKind::NixClosure);
            assert_eq!(format!("{:?}", nix.subject), format!("{:?}", path.subject));
            assert_eq!(nix.heuristic, path.heuristic);
            assert_eq!(nix.losers, path.losers);
            assert_ne!(nix.heuristic, Some(RootSelectionHeuristic::NixEvaluatedPackage));
        }
    }

    /// T006 — the tag means nothing outside a closure scan: a stray tag on a
    /// `--path` scan must not change the subject.
    #[test]
    fn m1377_the_tag_is_ignored_outside_a_closure_scan() {
        let components = vec![
            make_main_module("pkg:hackage/waybill-fixture-a@0.1", "/p/a.cabal", true),
            make_evaluated("pkg:generic/waybill-fixture-app@2.1"),
        ];
        let r = select(&components, ScanTargetKind::Path);
        assert!(matches!(r.subject, ResolvedRootSubject::MainModule(0)));
        assert_eq!(r.heuristic, None);
    }

    /// T006 — FR-004's wire name and the confidence the plan fixed.
    #[test]
    fn m1377_heuristic_name_and_confidence() {
        assert_eq!(RootSelectionHeuristic::NixEvaluatedPackage.name(), "nix-evaluated-package");
        assert!((RootSelectionHeuristic::NixEvaluatedPackage.confidence() - 0.99).abs() < f64::EPSILON);
    }

    /// T006 — the tag drives selection and is never emitted.
    #[test]
    fn m1377_the_tag_is_an_internal_emission_key() {
        assert!(is_internal_emission_key(NIX_EVALUATED_PACKAGE_KEY));
    }

    // ============================================================
    // Milestone 149: apply_main_module_drop_or_demote tests
    // ============================================================

    fn active_override() -> RootComponentOverride {
        RootComponentOverride {
            name: Some("widget-svc".to_string()),
            version: Some("1.2.3".to_string()),
            ..Default::default()
        }
    }

    /// Helper: build a non-main-module library component (no role tag).
    fn make_library(purl_str: &str) -> ResolvedComponent {
        let purl = Purl::new(purl_str).expect("valid purl");
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            name: purl.name().to_string(),
            version: purl.version().unwrap_or("0.0.0").to_string(),
            purl,
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 0.85,
                source_connection_ids: vec![],
                source_file_paths: vec![],
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: Vec::new(),
            hashes: vec![],
            supplier: None,
            cpes: vec![],
            advisories: vec![],
            occurrences: vec![],
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            sbom_tier: None,
            buildinfo_status: None,
            evidence_kind: None,
            binary_class: None,
            binary_stripped: None,
            linkage_kind: None,
            detected_go: None,
            confidence: None,
            binary_packed: None,
            npm_role: None,
            raw_version: None,
            parent_purl: None,
            co_owned_by: None,
            shade_relocation: None,
            external_references: Vec::new(),
            extra_annotations: BTreeMap::new(),
            binary_role: None,
        }
    }

    /// T009 — FR-007 + SC-003 regression guard: Path 1 (passthrough).
    /// Override INACTIVE → helper returns input verbatim, no redirected
    /// PURLs, no demote transformation. Main-module entries KEEP their
    /// `waybill:component-role` annotation.
    #[test]
    fn apply_drop_or_demote_no_override_is_passthrough_md149() {
        let components = vec![
            make_main_module("pkg:cargo/foo-internal@0.5.1", "/p/Cargo.toml", false),
            make_library("pkg:cargo/dep-a@1.0.0"),
        ];
        let result = apply_main_module_drop_or_demote(
            &components,
            &no_override(),
        );
        assert_eq!(result.effective_components.len(), 2,
            "passthrough MUST preserve every input component");
        assert!(result.retained_main_module_purls.is_empty(),
            "passthrough MUST NOT populate redirected PURLs");
        let preserved_main = result.effective_components.iter()
            .find(|c| c.purl.as_str() == "pkg:cargo/foo-internal@0.5.1")
            .expect("main-module entry preserved");
        assert_eq!(
            preserved_main.extra_annotations.get(COMPONENT_ROLE_KEY).and_then(|v| v.as_str()),
            Some(MAIN_MODULE_ROLE),
            "passthrough MUST preserve the main-module role tag (no demote when override inactive)",
        );
        assert!(
            !preserved_main.extra_annotations.contains_key(DEMOTED_FROM_MAIN_MODULE_KEY),
            "passthrough MUST NOT add the demote annotation",
        );
    }

    /// T007 — C-1.1 + C-2.2. One policy at every N, and retention must
    /// not touch the component's identity.
    #[test]
    fn m860_policy_is_identical_at_every_n_and_preserves_identity() {
        for n in 0..=3 {
            let mut components: Vec<ResolvedComponent> = (0..n)
                .map(|i| make_main_module(
                    &format!("pkg:cargo/mod-{i}@1.0.{i}"),
                    &format!("/p/{i}/Cargo.toml"),
                    false,
                ))
                .collect();
            components.push(make_library("pkg:cargo/dep@9.9.9"));
            let before = components.clone();
            let result = apply_main_module_drop_or_demote(&components, &active_override());

            assert_eq!(
                result.effective_components.len(), before.len(),
                "C-1.1: N={n} must retain every component, same as every other N",
            );
            assert_eq!(
                result.retained_main_module_purls.len(), n,
                "C-1.1: N={n} must report exactly {n} retained modules",
            );
            // C-2.2 — identity untouched by the demote transformation.
            for orig in before.iter().filter(|c| is_main_module(c)) {
                let got = result.effective_components.iter()
                    .find(|c| c.purl.as_str() == orig.purl.as_str())
                    .unwrap_or_else(|| panic!("{} retained at N={n}", orig.purl));
                assert_eq!(got.name, orig.name, "C-2.2: name must not change");
                assert_eq!(got.version, orig.version, "C-2.2: version must not change");
                assert_eq!(got.licenses, orig.licenses, "C-2.2: licenses must not change");
                assert_eq!(got.hashes, orig.hashes, "C-2.2: hashes must not change");
            }
        }
    }

    /// T008 — invariant I1 / FR-003 / C-8.2: retention must not produce a
    /// second root.
    ///
    /// This is the specific regression the milestone-077 clean-replacement
    /// design existed to prevent. That design dropped main modules *in
    /// order to* avoid two roots; this feature stops dropping them, so
    /// the guard has to move here rather than disappear.
    ///
    /// Asserted on the role annotation because that is what downstream
    /// type-derivation and root selection read. A component still
    /// carrying `main-module` after an override is a second root in
    /// everything but name.
    #[test]
    fn m860_retention_declares_no_second_root() {
        let components = vec![
            make_main_module("pkg:cargo/crate-a@0.1.0", "/p/a/Cargo.toml", false),
            make_main_module("pkg:cargo/crate-b@0.2.0", "/p/b/Cargo.toml", false),
            make_library("pkg:cargo/dep@1.0.0"),
        ];
        let result = apply_main_module_drop_or_demote(&components, &active_override());
        let still_root: Vec<&str> = result.effective_components.iter()
            .filter(|c| is_main_module(c))
            .map(|c| c.purl.as_str())
            .collect();
        assert!(
            still_root.is_empty(),
            "I1/FR-003: no retained component may keep the main-module role; found {still_root:?}",
        );
    }

    /// T019 — FR-011 / C-4.1. A module whose identity equals the
    /// override root's is the subject, not a second component.
    ///
    /// Synthetic because no corpus target exhibits this (research R6):
    /// all eleven mint `pkg:generic/<target>@<pin>` roots while their
    /// modules are ecosystem-typed. It is reachable in production
    /// because waybill mints `pkg:generic/` main modules for pip apps
    /// and npm CLI tools.
    #[test]
    fn m860_module_matching_the_override_identity_is_absorbed() {
        let over = RootComponentOverride {
            name: Some("widget-svc".to_string()),
            version: Some("1.2.3".to_string()),
            ..Default::default()
        };
        let subject = over
            .build_subject_purl("widget-svc", "1.2.3")
            .expect("subject purl");
        assert_eq!(subject, "pkg:generic/widget-svc@1.2.3", "precondition");

        let components = vec![
            make_main_module(&subject, "/p/pyproject.toml", false),
            make_main_module("pkg:generic/other-tool@9.9.9", "/p/other/pyproject.toml", false),
            make_library("pkg:pypi/dep@1.0.0"),
        ];
        let result = apply_main_module_drop_or_demote(&components, &over);

        assert!(
            !result.effective_components.iter().any(|c| c.purl.as_str() == subject),
            "FR-011: the colliding module must not be emitted separately — it IS the subject",
        );
        assert!(
            !result.retained_main_module_purls.iter().any(|p| p == &subject),
            "FR-011: no root->self anchor for the absorbed module",
        );
        assert!(
            result.effective_components.iter().any(|c| c.purl.as_str() == "pkg:generic/other-tool@9.9.9"),
            "a non-colliding module is still retained",
        );
        assert_eq!(
            result.retained_main_module_purls,
            vec!["pkg:generic/other-tool@9.9.9".to_string()],
        );
    }

    /// Was a milestone-149 pin asserting the drop path: override active
    /// + preserve off dropped the main module entirely.
    ///
    /// **Superseded by milestone 860 (#863).** There is no drop path any
    /// more — retention is unconditional. The assertions are inverted
    /// rather than the test deleted, so the supersession stays visible
    /// instead of looking like coverage that quietly vanished.
    #[test]
    fn apply_drop_or_demote_override_retains_main_module_m860() {
        let components = vec![
            make_main_module("pkg:cargo/foo-internal@0.5.1", "/p/Cargo.toml", false),
            make_library("pkg:cargo/dep-a@1.0.0"),
        ];
        let result = apply_main_module_drop_or_demote(&components, &active_override());
        assert_eq!(
            result.effective_components.len(), 2,
            "m860/FR-002: an override MUST NOT remove components",
        );
        let main = result.effective_components.iter()
            .find(|c| c.purl.as_str() == "pkg:cargo/foo-internal@0.5.1")
            .expect("main module retained, not dropped");
        assert!(
            !main.extra_annotations.contains_key(COMPONENT_ROLE_KEY),
            "m860/FR-003: the role tag MUST be removed so no second root is declared",
        );
        assert_eq!(
            main.extra_annotations.get(DEMOTED_FROM_MAIN_MODULE_KEY).and_then(|v| v.as_str()),
            Some("true"),
            "m860/FR-004: a retained module MUST stay distinguishable from a natural library",
        );
        assert_eq!(
            result.retained_main_module_purls,
            vec!["pkg:cargo/foo-internal@0.5.1".to_string()],
            "m860/FR-008: the root must depend on this PURL",
        );
    }

    /// T011 — FR-001 + FR-004 + US1 clarification Option A: Path 3 (demote).
    /// Override ACTIVE + preserve ON → main-module KEPT in
    /// effective_components with role-tag removed + demote annotation added;
    /// PURL STILL in redirected_main_module_purls so re-anchoring fires
    /// per Option A (demoted entry has no outbound dependsOn in wire output).
    #[test]
    fn apply_drop_or_demote_override_with_preserve_demotes_main_module_md149() {
        let components = vec![
            make_main_module("pkg:cargo/foo-internal@0.5.1", "/p/Cargo.toml", false),
            make_library("pkg:cargo/dep-a@1.0.0"),
        ];
        let result = apply_main_module_drop_or_demote(
            &components,
            &active_override(),
        );
        // Main-module KEPT + dep library: 2 entries.
        assert_eq!(result.effective_components.len(), 2);
        let demoted = result.effective_components.iter()
            .find(|c| c.purl.as_str() == "pkg:cargo/foo-internal@0.5.1")
            .expect("FR-001: main-module entry kept in effective_components");
        // Role tag REMOVED → downstream type-derivation flips to library.
        assert!(
            !demoted.extra_annotations.contains_key(COMPONENT_ROLE_KEY),
            "FR-003: main-module role tag MUST be removed so wire type derives to library",
        );
        // Demote annotation ADDED.
        assert_eq!(
            demoted.extra_annotations.get(DEMOTED_FROM_MAIN_MODULE_KEY),
            Some(&serde_json::Value::String("true".to_string())),
            "FR-004: demote annotation MUST be added",
        );
        // US1 clarification Option A: redirected PURL populated even when entry kept.
        assert_eq!(
            result.retained_main_module_purls,
            vec!["pkg:cargo/foo-internal@0.5.1".to_string()],
            "US1 Option A: demoted entry's PURL MUST be redirected so relationship re-anchoring fires (demoted entry has no outbound edges in wire output)",
        );
    }

    /// T012 — FR-005: demote preserves every field other than annotations.
    #[test]
    fn apply_drop_or_demote_demote_preserves_other_fields_md149() {
        let mut main_module = make_main_module(
            "pkg:cargo/foo-internal@0.5.1",
            "/p/Cargo.toml",
            false,
        );
        // Populate rich non-default values across the field surface.
        main_module.lifecycle_scope =
            Some(waybill_common::resolution::LifecycleScope::Runtime);
        main_module.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Source);
        main_module.evidence.confidence = 0.9;
        main_module.evidence.source_connection_ids = vec!["conn-42".to_string()];
        // Keep a snapshot of the non-annotation fields for assertion.
        let snapshot_name = main_module.name.clone();
        let snapshot_version = main_module.version.clone();
        let snapshot_parent_purl = main_module.parent_purl.clone();
        let snapshot_lifecycle = main_module.lifecycle_scope;
        let snapshot_sbom_tier = main_module.sbom_tier;
        let snapshot_hashes = main_module.hashes.clone();
        let snapshot_confidence = main_module.evidence.confidence;
        let snapshot_technique = main_module.evidence.technique.clone();
        let snapshot_conn_ids = main_module.evidence.source_connection_ids.clone();
        let snapshot_purl_str = main_module.purl.as_str().to_string();

        let components = vec![main_module];
        let result = apply_main_module_drop_or_demote(
            &components,
            &active_override(),
        );
        let demoted = result.effective_components.iter()
            .find(|c| c.purl.as_str() == snapshot_purl_str)
            .expect("demoted entry kept");
        // FR-005: every named field unchanged.
        assert_eq!(demoted.name, snapshot_name);
        assert_eq!(demoted.version, snapshot_version);
        assert_eq!(demoted.parent_purl, snapshot_parent_purl);
        assert_eq!(demoted.lifecycle_scope, snapshot_lifecycle);
        assert_eq!(demoted.sbom_tier, snapshot_sbom_tier);
        assert_eq!(demoted.hashes, snapshot_hashes);
        assert_eq!(demoted.evidence.confidence, snapshot_confidence);
        assert_eq!(demoted.evidence.technique, snapshot_technique);
        assert_eq!(demoted.evidence.source_connection_ids, snapshot_conn_ids);
    }

    /// Was a milestone-149 pin asserting Edge Case 4 / FR-013: with more
    /// than one main module the preserve flag was a no-op and everything
    /// was dropped, "because there's no SINGLE manifest-derived
    /// main-module to demote".
    ///
    /// **Superseded by milestone 860 (#863).** That reasoning is about
    /// root SELECTION; it does not follow that the modules should be
    /// deleted. On real workspaces it removed 16 of 61 components from
    /// maven-guice and 4 of 109 from python-flask — including
    /// `pkg:pypi/flask@3.1.2`, Flask itself.
    #[test]
    fn apply_drop_or_demote_multi_main_module_retains_all_m860() {
        let components = vec![
            make_main_module("pkg:cargo/crate-a@0.1.0", "/p/a/Cargo.toml", false),
            make_main_module("pkg:cargo/crate-b@0.2.0", "/p/b/Cargo.toml", false),
            make_library("pkg:cargo/dep@1.0.0"),
        ];
        let result = apply_main_module_drop_or_demote(&components, &active_override());
        assert_eq!(
            result.effective_components.len(), 3,
            "m860/FR-005: N>1 follows the same policy as N=1 — nothing is dropped",
        );
        assert_eq!(
            result.retained_main_module_purls.len(), 2,
            "m860/FR-008: the root must depend on BOTH retained modules",
        );
        for purl in ["pkg:cargo/crate-a@0.1.0", "pkg:cargo/crate-b@0.2.0"] {
            let c = result.effective_components.iter()
                .find(|c| c.purl.as_str() == purl)
                .unwrap_or_else(|| panic!("{purl} retained"));
            assert_eq!(
                c.extra_annotations.get(DEMOTED_FROM_MAIN_MODULE_KEY).and_then(|v| v.as_str()),
                Some("true"),
                "m860: every retained module carries the demote annotation, not just one",
            );
        }
    }

    /// T014 — US1 Option A regression guard: demoted entry's PURL is in
    /// redirected_main_module_purls (matters because milestone-084 logic
    /// re-anchors deps off it onto the operator-override root; demoted
    /// entry has zero outbound edges in wire output).
    #[test]
    fn apply_drop_or_demote_demoted_entry_purl_is_redirected_for_re_anchoring_md149() {
        let components = vec![make_main_module(
            "pkg:npm/foo-internal@0.5.1",
            "/p/package.json",
            false,
        )];
        let result = apply_main_module_drop_or_demote(
            &components,
            &active_override(),
        );
        assert_eq!(result.effective_components.len(), 1, "demoted entry kept");
        assert!(
            result.retained_main_module_purls
                .contains(&"pkg:npm/foo-internal@0.5.1".to_string()),
            "US1 Option A: demoted PURL MUST be in redirected (drives milestone-084 \
             re-anchoring; demoted entry has empty dependsOn in wire output)",
        );
    }

    /// T014b — FR-009 + Edge Case 5 (M1 analyze-finding fix): when a
    /// transitive library dep happens to share the manifest-main-module
    /// PURL (rare; theoretical), the deduplicator's existing
    /// (ecosystem, name, version, parent_purl) group-key merges them
    /// pre-helper. The helper sees the single merged entry and demotes
    /// it correctly. This test asserts the helper's behavior is invariant
    /// over whether the input was a merged-from-collision case or a
    /// natural single-entry case — both produce the same output shape.
    #[test]
    fn apply_drop_or_demote_handles_pre_merged_collision_entry_md149() {
        // Simulate a merged-from-collision entry: it has the main-module
        // role tag (because the main-module reader's emission won the
        // confidence tiebreak in dedup) AND extra source_file_paths
        // (because the colliding library dep contributed its paths
        // during the within-group merge at deduplicator.rs:74-78).
        let mut merged = make_main_module(
            "pkg:cargo/foo-internal@0.5.1",
            "/p/Cargo.toml",
            false,
        );
        // Two source paths instead of zero — the collision contribution.
        merged.evidence.source_file_paths = vec![
            "Cargo.toml".to_string(),
            "vendor/foo-internal/Cargo.toml".to_string(),
        ];

        let components = vec![merged];
        let result = apply_main_module_drop_or_demote(
            &components,
            &active_override(),
        );
        // The merged entry demotes cleanly: role tag removed, annotation added,
        // source_file_paths PRESERVED verbatim (FR-005).
        assert_eq!(result.effective_components.len(), 1);
        let demoted = &result.effective_components[0];
        assert!(!demoted.extra_annotations.contains_key(COMPONENT_ROLE_KEY));
        assert_eq!(
            demoted.extra_annotations.get(DEMOTED_FROM_MAIN_MODULE_KEY),
            Some(&serde_json::Value::String("true".to_string())),
        );
        // FR-005 + FR-009: source_file_paths from the pre-helper merge
        // are preserved on the demoted entry.
        assert_eq!(
            demoted.evidence.source_file_paths,
            vec![
                "Cargo.toml".to_string(),
                "vendor/foo-internal/Cargo.toml".to_string(),
            ],
        );
    }

    // ============================================================
    // Spec 1543 (#1601): a workspace root at the scan root is the subject
    // ============================================================

    fn make_workspace_root(purl_str: &str, manifest: &str) -> ResolvedComponent {
        let mut c = make_library(purl_str);
        c.extra_annotations.insert(COMPONENT_ROLE_KEY.to_string(), serde_json::json!("workspace-root"));
        c.evidence.source_file_paths = vec![manifest.to_string()];
        c
    }

    fn make_cmake_project(purl: &str, lists: &str, at_root: bool, scope: Option<LifecycleScope>) -> ResolvedComponent {
        let mut c = make_main_module(purl, lists, at_root);
        waybill_common::types::vocab::set_source_mechanism(&mut c.extra_annotations, waybill_common::types::vocab::SourceMechanism::CmakeProject);
        c.lifecycle_scope = scope;
        c
    }

    /// Spec 1618 (research R2): a CMake-only tree's projects compete as main
    /// modules do.
    #[test]
    fn s1618_cmake_only_projects_compete() {
        let one = vec![make_cmake_project("pkg:generic/waybill-fixture-top@1", "/p/CMakeLists.txt", true, None)];
        let r = select_root_without_repository(&one, &no_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert!(matches!(r.subject, ResolvedRootSubject::MainModule(0)), "{:?}", r.subject);
        assert_eq!(r.heuristic, None);
        let several = vec![
            make_cmake_project("pkg:generic/waybill-fixture-lib@1", "/p/lib/CMakeLists.txt", false, None),
            make_cmake_project("pkg:generic/waybill-fixture-top@1", "/p/CMakeLists.txt", true, None),
        ];
        let r = select_root_without_repository(&several, &no_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert!(matches!(r.subject, ResolvedRootSubject::MainModule(1)), "{:?}", r.subject);
        assert_eq!(r.heuristic, Some(RootSelectionHeuristic::RepoRoot));
    }

    /// Spec 1618 (research R2): with any other ecosystem's main module, CMake
    /// projects are not candidates: the same fast path, no heuristic, no
    /// losers, as without them.
    #[test]
    fn s1618_another_ecosystem_keeps_the_root() {
        let comps = vec![
            make_cmake_project("pkg:generic/waybill-fixture-top@1", "/p/CMakeLists.txt", true, None),
            make_main_module("pkg:pypi/waybill-fixture-py@0.1.0", "/p/py/pyproject.toml", false),
            make_cmake_project("pkg:generic/waybill-fixture-lib@1", "/p/lib/CMakeLists.txt", false, None),
        ];
        let r = select_root_without_repository(&comps, &no_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert!(matches!(r.subject, ResolvedRootSubject::MainModule(1)), "{:?}", r.subject);
        assert_eq!(r.heuristic, None);
        assert!(r.losers.is_empty(), "{:?}", r.losers);
    }

    /// Spec 1618: a test or example project is never the subject.
    #[test]
    fn s1618_a_scoped_project_is_not_a_candidate() {
        let comps = vec![
            make_cmake_project("pkg:generic/waybill-fixture-t@1", "/p/tests/CMakeLists.txt", false, Some(LifecycleScope::Test)),
        ];
        let r = select_root_without_repository(&comps, &no_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert_eq!(r.heuristic, Some(RootSelectionHeuristic::SyntheticPlaceholder));
    }

    fn members() -> Vec<ResolvedComponent> {
        vec![
            make_main_module("pkg:pypi/waybill-fixture-a@0.1.0", "/p/a/pyproject.toml", false),
            make_main_module("pkg:pypi/waybill-fixture-root@5.0.0", "/p/pyproject.toml", true),
        ]
    }

    #[test]
    fn s1543_one_workspace_root_at_the_scan_root_is_the_subject() {
        let mut comps = members();
        comps.push(make_workspace_root("pkg:generic/waybill-fixture-ws", "pyproject.toml"));
        let r = select_root_without_repository(&comps, &no_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert!(matches!(r.subject, ResolvedRootSubject::MainModule(2)), "{:?}", r.subject);
        assert_eq!(r.heuristic, Some(RootSelectionHeuristic::WorkspaceRoot));
        assert_eq!(r.heuristic.map(|h| (h.name(), h.confidence())), Some(("workspace-root", 0.95)));
        let losers: Vec<&str> = r.losers.iter().map(|p| p.as_str()).collect();
        assert_eq!(losers, ["pkg:pypi/waybill-fixture-a@0.1.0", "pkg:pypi/waybill-fixture-root@5.0.0"]);
    }

    fn make_therock_release(purl_str: &str) -> ResolvedComponent {
        let mut c = make_library(purl_str);
        c.extra_annotations.insert(COMPONENT_ROLE_KEY.to_string(), serde_json::json!("main-module"));
        c.extra_annotations.insert(crate::scan_fs::package_db::therock::RELEASE_ROOT_KEY.to_string(), serde_json::json!(true));
        c
    }

    /// Spec 2000 (#1867): a component's own directory is the one
    /// `waybill:workspace-member` records; with two, or none, there is no
    /// one directory and the LCP rule keeps its manifest-parent fallback.
    #[test]
    fn s2000_own_workspace_dir_needs_exactly_one() {
        let with = |v: serde_json::Value| {
            let mut c = make_library("pkg:pypi/waybill-fixture-py@1.0.0");
            c.extra_annotations.insert("waybill:workspace-member".to_string(), v);
            c
        };
        assert_eq!(own_workspace_dir(&with(serde_json::json!("[\"x/py\"]"))), Some(PathBuf::from("x/py")));
        assert_eq!(own_workspace_dir(&with(serde_json::json!("[\".\"]"))), Some(PathBuf::new()));
        assert_eq!(own_workspace_dir(&with(serde_json::json!("[\"a\",\"b\"]"))), None);
        assert_eq!(own_workspace_dir(&make_library("pkg:pypi/waybill-fixture-py@1.0.0")), None);
    }

    /// Spec 1713 (FR-013): one tagged release is the subject, over other
    /// main modules; two (or none) fall through to the ladder.
    #[test]
    fn s1713_the_therock_release_rung() {
        let mut comps = members();
        comps.push(make_therock_release("pkg:generic/rocm@9.9.0a20260101"));
        let r = select_root_without_repository(&comps, &no_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert!(matches!(r.subject, ResolvedRootSubject::MainModule(2)), "{:?}", r.subject);
        assert_eq!(r.heuristic.map(|h| (h.name(), h.confidence())), Some(("therock-release", 0.95)));
        assert_eq!(r.losers.len(), 2);
        assert_eq!(r.record().unwrap()["heuristic"], "therock-release");

        comps.push(make_therock_release("pkg:generic/rocm@9.9.1"));
        let r = select_root_without_repository(&comps, &no_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert_ne!(r.heuristic, Some(RootSelectionHeuristic::TheRockRelease), "two tags: the ladder decides");

        let r = select_root_without_repository(&members(), &no_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert_ne!(r.heuristic, Some(RootSelectionHeuristic::TheRockRelease));
        assert!(is_internal_emission_key(crate::scan_fs::package_db::therock::RELEASE_ROOT_KEY));
        assert!(is_internal_emission_key(crate::scan_fs::package_db::licence_files::LICENCE_SOURCES_KEY));
    }

    #[test]
    fn s1543_a_workspace_root_below_the_scan_root_is_not_promoted() {
        let mut comps = members();
        comps.push(make_workspace_root("pkg:generic/waybill-fixture-ws", "proj/pyproject.toml"));
        let r = select_root_without_repository(&comps, &no_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert_ne!(r.heuristic, Some(RootSelectionHeuristic::WorkspaceRoot));
        assert!(!matches!(r.subject, ResolvedRootSubject::MainModule(2)), "{:?}", r.subject);
    }

    #[test]
    fn s1543_two_workspace_roots_at_the_scan_root_promote_neither() {
        let mut comps = members();
        comps.push(make_workspace_root("pkg:generic/waybill-fixture-ws", "pyproject.toml"));
        comps.push(make_workspace_root("pkg:generic/waybill-fixture-mono", "package.json"));
        let r = select_root_without_repository(&comps, &no_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert_ne!(r.heuristic, Some(RootSelectionHeuristic::WorkspaceRoot));
        assert!(!matches!(r.subject, ResolvedRootSubject::MainModule(2 | 3)), "{:?}", r.subject);
    }

    #[test]
    fn s1543_no_workspace_root_leaves_the_ladder_unchanged() {
        let r = select_root_without_repository(&members(), &no_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert_ne!(r.heuristic, Some(RootSelectionHeuristic::WorkspaceRoot));
    }

    #[test]
    fn s1543_an_operator_override_or_an_image_outranks_the_workspace_root() {
        let mut comps = members();
        comps.push(make_workspace_root("pkg:generic/waybill-fixture-ws", "pyproject.toml"));
        let r = select_root_without_repository(&comps, &active_override(), None, "t", "0.0.0", ScanTargetKind::Path);
        assert!(matches!(r.subject, ResolvedRootSubject::OperatorOverride), "{:?}", r.subject);
        let r = select_root_without_repository(&comps, &no_override(), None, "t", "0.0.0", ScanTargetKind::ExplicitImage);
        assert_eq!(r.heuristic, Some(RootSelectionHeuristic::ExplicitScanTarget));
    }

    /// Spec 1695 (#1851): the root does not change because a reader was lost.
    mod s1695 {
        use super::*;
        use crate::scan_fs::catalog::failures::CatalogFailure;
        use crate::scan_fs::catalog::Reason;
        use crate::scan_fs::ScanMode;
        use std::path::Path;

        const SCAN: &str = "/waybill-fixture-scan";

        /// A main module located by a manifest path relative to the scan root.
        fn module(name: &str, manifest: &str) -> ResolvedComponent {
            let mut c = make_main_module(&format!("pkg:golang/example.invalid/{name}@v1.0.0"), manifest, false);
            c.evidence.source_file_paths = vec![manifest.to_string()];
            c
        }

        fn gap(file: Option<&str>) -> CatalogFailure {
            CatalogFailure {
                cataloger: "npm",
                reason: Reason::UnsupportedLockfileVersion,
                file: file.map(str::to_string),
                input: None,
                ecosystems: vec!["npm"],
            }
        }

        fn failure(cataloger: &'static str, reason: Reason, file: Option<&str>) -> CatalogFailure {
            CatalogFailure { cataloger, reason, file: file.map(str::to_string), input: None, ecosystems: vec![] }
        }

        fn marked(mut comps: Vec<ResolvedComponent>, failures: &[CatalogFailure]) -> Vec<ResolvedComponent> {
            mark_uncontained(&mut comps, failures, Path::new(SCAN), ScanMode::Path);
            comps
        }

        fn mark(c: &ResolvedComponent) -> Vec<String> {
            uncontained_losses(c)
        }

        fn select(comps: &[ResolvedComponent]) -> RootSelectionResult {
            select_root_without_repository(comps, &no_override(), None, "t", "0.0.0", ScanTargetKind::Path)
        }

        fn dir_of(c: &ResolvedComponent) -> Option<String> {
            own_directory(c, &[std::path::PathBuf::from(SCAN)], ScanMode::Path)
        }

        /// Spec 2004 (D4): a file under a skipped directory is not a project
        /// a reader lost, so it marks no main module; a known gap at the
        /// same file does (the control).
        #[test]
        fn s2004_a_skipped_file_marks_no_main_module() {
            let app = || vec![module("app", "app/package.json")];
            let skipped = failure("npm", Reason::DirectorySkipped, Some("dist/x/package.json"));
            assert!(marked(app(), &[skipped]).iter().all(|c| mark(c).is_empty()));
            let lost = failure("npm", Reason::UnsupportedLockfileVersion, Some("dist/x/package.json"));
            assert!(marked(app(), &[lost]).iter().any(|c| !mark(c).is_empty()), "control");
        }

        #[test]
        fn a_projects_own_directory_is_derived_from_what_its_reader_recorded() {
            assert_eq!(dir_of(&module("a", "sub/proj/go.mod")).as_deref(), Some("sub/proj"));
            assert_eq!(dir_of(&module("a", "go.mod")).as_deref(), Some(""), "a root-level manifest is at the scan root");
            assert_eq!(dir_of(&module("a", "sub\\proj\\go.mod")).as_deref(), Some("sub/proj"), "backslashes");
            // A directory marker names the directory itself.
            assert_eq!(dir_of(&module("a", &format!("path+file://{SCAN}/sub/py"))).as_deref(), Some("sub/py"));
            assert_eq!(dir_of(&module("a", &format!("path+file://{SCAN}"))).as_deref(), Some(""));
            // A marker outside the scan root locates nothing.
            assert_eq!(dir_of(&module("a", "path+file:///elsewhere/py")), None);
            // No recorded source at all.
            let mut bare = module("a", "go.mod");
            bare.evidence.source_file_paths.clear();
            bare.extra_annotations.remove("waybill:source-files");
            assert_eq!(dir_of(&bare), None);
        }

        /// A cargo crate records its workspace's lockfile; the hint is its own
        /// directory. Inside an opened archive the hint is a path of the inner
        /// scan and is not used.
        #[test]
        fn the_cargo_hint_locates_a_crate_except_inside_an_archive() {
            let mut member = module("crate", "Cargo.lock");
            member.extra_annotations.insert(MANIFEST_DIR_KEY.to_string(), serde_json::json!(format!("path+file://{SCAN}/crates/a")));
            assert_eq!(dir_of(&member).as_deref(), Some("crates/a"), "not the lockfile's directory");
            let mut single = module("crate", "Cargo.lock");
            single.extra_annotations.insert(MANIFEST_DIR_KEY.to_string(), serde_json::json!(format!("path+file://{SCAN}")));
            assert_eq!(dir_of(&single).as_deref(), Some(""));
            let mut archived = module("crate", "pkgs/x.tar!/inner/Cargo.lock");
            archived.extra_annotations.insert(MANIFEST_DIR_KEY.to_string(), serde_json::json!(format!("path+file://{SCAN}")));
            assert_eq!(dir_of(&archived).as_deref(), Some("pkgs/x.tar!/inner"), "the hint is ignored");
        }

        /// Spec 1700 (research R5): the scan command marks main modules
        /// before the resolved phase runs and appends that phase's
        /// failures after, so a lost file tier leaves the inferred root.
        /// Control: the same failure from a tree-phase cataloger, present
        /// when the modules are marked, withdraws it.
        #[test]
        fn s1700_a_resolved_phase_failure_does_not_withdraw_the_root() {
            let lost_file_tier = failure("file", Reason::UnreadableInput, None);
            let mut failures: Vec<CatalogFailure> = Vec::new();
            let comps = marked(vec![module("only", "sub/only/go.mod")], &failures);
            failures.push(lost_file_tier.clone());
            let r = select(&comps);
            assert!(matches!(r.subject, ResolvedRootSubject::MainModule(0)), "{:?}", r.subject);
            assert!(r.lost_catalogers.is_empty());
            let comps = marked(vec![module("only", "sub/only/go.mod")], &[lost_file_tier]);
            let r = select(&comps);
            assert!(!matches!(r.subject, ResolvedRootSubject::MainModule(_)), "{:?}", r.subject);
            assert_eq!(r.lost_catalogers, ["file"]);
        }

        #[test]
        fn a_known_gap_marks_the_projects_that_do_not_contain_it() {
            let comps = marked(
                vec![
                    module("beside", "rust/go.mod"),
                    module("root", "go.mod"),
                    module("same", "legacy/go.mod"),
                    module("above", "legacy/sub/go.mod"),
                    module("prefix", "leg/go.mod"),
                ],
                &[gap(Some("legacy/package-lock.json"))],
            );
            assert_eq!(mark(&comps[0]), ["npm"], "a sibling");
            assert!(mark(&comps[1]).is_empty(), "the scan root contains everything");
            assert!(mark(&comps[2]).is_empty(), "a directory contains itself");
            assert_eq!(mark(&comps[3]), ["npm"], "the loss is above this project, not inside it");
            assert_eq!(mark(&comps[4]), ["npm"], "`leg` is not an ancestor of `legacy`");
        }

        #[test]
        fn a_loss_inside_an_archive_is_at_the_archives_directory() {
            let comps = marked(
                vec![module("a", "a/go.mod"), module("b", "b/go.mod")],
                &[gap(Some("a/x.tar!/inner/package-lock.json"))],
            );
            assert!(mark(&comps[0]).is_empty());
            assert_eq!(mark(&comps[1]), ["npm"]);
            // A project inside the same archive does not contain it: what
            // the archive held beside that project was not seen.
            let comps = marked(
                vec![module("in", "a/x.tar!/inner/go.mod")],
                &[gap(Some("a/x.tar!/inner/package-lock.json"))],
            );
            assert_eq!(mark(&comps[0]), ["npm"]);
        }

        #[test]
        fn a_project_with_no_derivable_directory_contains_nothing() {
            let mut unknown = module("u", "go.mod");
            unknown.evidence.source_file_paths.clear();
            unknown.extra_annotations.remove("waybill:source-files");
            let comps = marked(vec![unknown], &[gap(Some("third_party/x/package-lock.json"))]);
            assert_eq!(mark(&comps[0]), ["npm"]);
        }

        /// A failure is anywhere, whether or not it names a file; so is a
        /// known gap with no file. A cataloger that ran without an input is
        /// no loss.
        #[test]
        fn a_failure_is_anywhere_and_an_unavailable_input_is_no_loss() {
            let trees = || vec![module("root", "go.mod"), module("sub", "app/go.mod")];
            for record in [
                failure("x", Reason::RegistrationFailed, None),
                failure("x", Reason::UndeclaredFact, None),
                failure("x", Reason::RegistrationFailed, Some("app/third_party/y.json")),
            ] {
                let comps = marked(trees(), &[record]);
                assert!(mark(&comps[0]).is_empty(), "only the scan root contains anywhere");
                assert_eq!(mark(&comps[1]), ["x"], "even when the failure names a file beneath the project");
            }
            let comps = marked(trees(), &[gap(None)]);
            assert_eq!(mark(&comps[1]), ["npm"], "a known gap with no file");
            let ran_without = CatalogFailure {
                cataloger: "cmake",
                reason: Reason::InputUnavailable,
                file: None,
                input: Some("git-submodule"),
                ecosystems: vec![],
            };
            let comps = marked(trees(), &[ran_without]);
            assert!(mark(&comps[0]).is_empty() && mark(&comps[1]).is_empty());
        }

        #[test]
        fn the_mark_names_each_cataloger_once_and_is_recomputed() {
            let failures =
                [gap(Some("b/package-lock.json")), gap(Some("c/package-lock.json")), failure("a", Reason::UndeclaredFact, None)];
            let mut comps = marked(vec![module("m", "app/go.mod")], &failures);
            assert_eq!(mark(&comps[0]), ["a", "npm"], "sorted, each once");
            // A second run with no loss clears it; only main modules are marked.
            mark_uncontained(&mut comps, &[], Path::new(SCAN), ScanMode::Path);
            assert!(mark(&comps[0]).is_empty());
            let mut library = module("lib", "app/go.mod");
            library.extra_annotations.remove(COMPONENT_ROLE_KEY);
            let comps = marked(vec![library], &failures);
            assert!(mark(&comps[0]).is_empty());
        }

        #[test]
        fn a_marked_sole_project_is_not_inferred_as_the_root() {
            let lost = [gap(Some("other/package-lock.json"))];
            let comps = marked(vec![module("app", "app/go.mod")], &lost);
            let r = select(&comps);
            assert!(matches!(r.subject, ResolvedRootSubject::SyntheticPlaceholder { .. }), "{:?}", r.subject);
            assert_eq!(r.heuristic, Some(RootSelectionHeuristic::SyntheticPlaceholder));
            assert_eq!(r.losers.len(), 1, "the project is listed as not chosen");
            assert_eq!(r.lost_catalogers, ["npm"]);
            assert_eq!(
                r.record().unwrap().to_string(),
                r#"{"confidence":0.3,"heuristic":"synthetic-placeholder","lost-catalogers":["npm"]}"#
            );
            // Control: the same project with nothing lost is the root, with no record.
            let control = select(&marked(vec![module("app", "app/go.mod")], &[]));
            assert!(matches!(control.subject, ResolvedRootSubject::MainModule(0)));
            assert!(control.lost_catalogers.is_empty() && control.record().is_none());
            // And with the loss beneath it.
            let beneath = select(&marked(vec![module("app", "app/go.mod")], &[gap(Some("app/third_party/package-lock.json"))]));
            assert!(matches!(beneath.subject, ResolvedRootSubject::MainModule(0)));
            assert!(beneath.record().is_none());
        }

        #[test]
        fn a_marked_pick_of_the_prefix_rule_is_withdrawn() {
            let tree = || vec![module("svc", "svc/go.mod"), module("gen", "svc/tools/gen/go.mod")];
            let control = select(&marked(tree(), &[]));
            assert_eq!(control.heuristic, Some(RootSelectionHeuristic::LongestCommonPrefix), "control: the tree reaches the rule");
            let r = select(&marked(tree(), &[gap(Some("other/package-lock.json"))]));
            assert!(matches!(r.subject, ResolvedRootSubject::SyntheticPlaceholder { .. }));
            assert_eq!(r.losers.len(), 2);
            assert_eq!(r.lost_catalogers, ["npm"]);
            // The loss inside the pick leaves it chosen, by the same rule.
            let inside = select(&marked(tree(), &[gap(Some("svc/vendor/package-lock.json"))]));
            assert_eq!(inside.heuristic, Some(RootSelectionHeuristic::LongestCommonPrefix));
            assert!(inside.lost_catalogers.is_empty());
        }

        /// A pick at the scan root contains everything, so the repo-root and
        /// ecosystem-priority rules answer as before, by the same rule and
        /// with the same list, even when another candidate is marked.
        #[test]
        fn a_pick_at_the_scan_root_is_never_withdrawn() {
            let mut root = module("root", "go.mod");
            root.extra_annotations.insert(IS_WORKSPACE_ROOT_KEY.to_string(), serde_json::json!(true));
            let tree = || vec![root.clone(), module("tool", "tools/gen/go.mod")];
            let control = select(&marked(tree(), &[]));
            let r = select(&marked(tree(), &[failure("x", Reason::RegistrationFailed, None)]));
            assert_eq!(r.heuristic, Some(RootSelectionHeuristic::RepoRoot));
            assert!(matches!(r.subject, ResolvedRootSubject::MainModule(0)));
            assert_eq!(r.losers, control.losers);
            assert_eq!(r.record(), control.record());
        }

        #[test]
        fn the_maven_coordinate_fallback_names_the_lost_catalogers() {
            let coord = ScanTargetCoord { group: "g".into(), artifact: "a".into(), version: "1".into() };
            let comps = marked(vec![module("app", "app/go.mod")], &[gap(Some("other/package-lock.json"))]);
            let r = select_root_without_repository(&comps, &no_override(), Some(&coord), "t", "0.0.0", ScanTargetKind::Path);
            assert!(matches!(r.subject, ResolvedRootSubject::MavenCoord));
            assert_eq!(r.lost_catalogers, ["npm"]);
        }

        /// The rules that are told the subject ignore marks.
        #[test]
        fn told_subjects_ignore_marks() {
            let comps = marked(vec![module("app", "app/go.mod")], &[gap(Some("other/package-lock.json"))]);
            let image = select_root_without_repository(&comps, &no_override(), None, "t", "0.0.0", ScanTargetKind::ExplicitImage);
            assert_eq!(image.heuristic, Some(RootSelectionHeuristic::ExplicitScanTarget));
            assert!(image.lost_catalogers.is_empty());
            let over = RootComponentOverride { name: Some("named".into()), ..RootComponentOverride::default() };
            let named = select_root_without_repository(&comps, &over, None, "t", "0.0.0", ScanTargetKind::Path);
            assert!(matches!(named.subject, ResolvedRootSubject::OperatorOverride));
            assert!(named.lost_catalogers.is_empty());
        }

        #[test]
        fn the_two_keys_are_never_emitted() {
            assert!(is_internal_emission_key(UNCONTAINED_LOSSES_KEY));
            assert!(is_internal_emission_key(MANIFEST_DIR_KEY));
        }
    }
}
