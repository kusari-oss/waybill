//! Milestone 188 (#455) — Helm chart scanning.
//!
//! Two-layer emission per spec.md:
//!
//! - **US1 chart-level**: parse `Chart.yaml` + `Chart.lock` +
//!   `charts/*.tgz` recursively; emit one `pkg:helm/<repo>/<name>@<version>`
//!   component per declared/locked/packaged dep. `Chart.lock` is
//!   authoritative over `Chart.yaml` when both present
//!   (package-lock.json > package.json precedent).
//!
//! - **US2 template-level**: scan `templates/*.yaml` + `crds/*.yaml`
//!   for `image: <ref>` extraction using a permissive line-based regex
//!   with Go-template tolerance. Unresolved
//!   `{{ .Values.image.tag }}` placeholders emit as
//!   `pkg:generic/<placeholder>` with `waybill:image-ref-unresolved =
//!   "true"` property. Resolved refs emit as
//!   `pkg:docker/<name>@<tag>` (tagged) or
//!   `pkg:oci/<name>@sha256:<digest>` (digested).
//!
//! - **US3 rendered (opt-in `--helm-render`)**: shell out to
//!   `helm template <chart-dir>` with a 60s timeout + env override. On
//!   success: extracts image refs from the fully-rendered YAML (higher
//!   fidelity, no placeholder markers). On failure (helm missing, exit
//!   non-zero, timeout): WARN + fall back to US2 unrendered extraction.
//!
//! **Native-field audit per Constitution Principle V** (documented in
//! `docs/reference/sbom-format-mapping.md` §Milestone 188 addendum):
//! Two new `waybill:*` properties added — `waybill:image-ref-unresolved`
//! (per-component) + `waybill:image-extraction-completeness` (document
//! scope, plumbed via `ScanDiagnostics.helm_extraction_mode`). No native
//! CDX / SPDX 2.3 / SPDX 3 construct exists for either concept.
//!
//! Auto-detection at `<scan-root>/Chart.yaml` presence (research §R1).
//! Composability preserved — other package-DB readers run alongside
//! per Clarifications Q1.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use flate2::read::GzDecoder;
use regex::Regex;
use serde::Deserialize;

use waybill_common::types::purl::Purl;

use waybill_catalog::entry::PackageDbEntry;

// -----------------------------------------------------------------
// Milestone 203 (#553) — `--helm-render` subprocess types + helper.
// -----------------------------------------------------------------

/// Failure classes for the `helm template` subprocess path (m203 US3).
/// Every variant triggers a WARN-log + fallback to unrendered extraction
/// at the `helm::read` branch site. Scan never aborts due to helm-render
/// issues (FR-007 + Constitution Principle III fail-graceful posture).
#[derive(Debug, thiserror::Error)]
pub(super) enum HelmRenderError {
    #[error("`helm` binary not found on $PATH")]
    BinaryNotFound,

    #[error("`helm template` exited with code {code}; stderr head: {stderr_head}")]
    NonZeroExit { code: i32, stderr_head: String },

    #[error("`helm template` exceeded {timeout_secs}s timeout")]
    Timeout { timeout_secs: u64 },

    #[error("`helm template` I/O error: {0}")]
    IoError(#[from] std::io::Error),
}

pub use waybill_catalog::options::HelmOptions;

pub use waybill_catalog::options::DEFAULT_RENDER_TIMEOUT;

pub use waybill_catalog::options::HELM_OPTIONS_OFF;

/// Cap the first `max_lines` lines of a UTF-8-lossy stderr byte buffer
/// per m188 FR-018 (secrets guard). Prevents kubeconfig / secret leakage
/// in WARN logs from `helm template` subprocess stderr.
fn cap_stderr_lines(bytes: &[u8], max_lines: usize) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.lines()
        .take(max_lines)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Milestone 203 (FR-001, closes #553): shell out to `helm template
/// <chart-dir>` and extract image refs from the fully-rendered stdout.
/// Reuses the m055 `run_go_mod_graph` subprocess-with-timeout pattern:
/// probe binary → spawn worker thread → main-thread `recv_timeout`.
/// Same pattern as m053 (`git describe`) + m173 (warm-go-cache).
///
/// Returns `Ok(refs)` on successful helm template + regex extraction.
/// Returns `Err(HelmRenderError::*)` on any failure class; caller
/// WARN-logs + falls back to `extract_image_refs_unrendered`.
pub(super) fn extract_image_refs_rendered(
    chart_dir: &Path,
    timeout: Duration,
) -> Result<Vec<ImageRef>, HelmRenderError> {
    use std::process::Command;
    use std::sync::mpsc;
    use std::thread;

    // Probe: `helm version --short` — fails fast on missing binary.
    match Command::new("helm").arg("version").arg("--short").output() {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(HelmRenderError::BinaryNotFound);
        }
        Err(e) => return Err(HelmRenderError::IoError(e)),
    }

    // Spawn `helm template` in a worker thread so main can enforce
    // timeout via `recv_timeout`. Worker leaks on timeout (documented
    // per m055 comment at go_mod_graph.rs:117-118) — subprocess reaped
    // by the OS eventually.
    let (tx, rx) = mpsc::channel();
    let chart_dir_owned = chart_dir.to_path_buf();
    thread::spawn(move || {
        let result = Command::new("helm")
            .args(["template", &chart_dir_owned.to_string_lossy()])
            .output();
        let _ = tx.send(result);
    });

    let output = match rx.recv_timeout(timeout) {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => return Err(HelmRenderError::IoError(e)),
        Err(_) => {
            return Err(HelmRenderError::Timeout {
                timeout_secs: timeout.as_secs(),
            });
        }
    };

    if !output.status.success() {
        return Err(HelmRenderError::NonZeroExit {
            code: output.status.code().unwrap_or(-1),
            stderr_head: cap_stderr_lines(&output.stderr, 20),
        });
    }

    // Success: apply the existing IMAGE_REGEX to the rendered stdout.
    // Use a synthetic path "helm-template-rendered" for the source_path
    // field since the ref came from post-render stdout, not a specific
    // template file.
    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let mut refs = Vec::new();
    for caps in image_regex().captures_iter(&stdout_str) {
        if let Some(m) = caps.get(1) {
            let raw = m.as_str().trim().to_string();
            if raw.is_empty() {
                continue;
            }
            let kind = classify_image_ref(&raw);
            refs.push(ImageRef {
                raw,
                kind,
                source_path: RENDERED_SOURCE_PATH.to_string(),
            });
        }
    }
    Ok(refs)
}

/// Depth cap for recursive `charts/*.tgz` descent per FR-005. Matches
/// m114 filesystem walker's depth ceiling.
const MAX_CHART_RECURSION_DEPTH: usize = 12;

pub use waybill_catalog::options::HelmRenderMode;

// -----------------------------------------------------------------
// Milestone 188 (#455) — Chart.yaml + Chart.lock deserialization types.
// -----------------------------------------------------------------

/// Deserialized `Chart.yaml`. Follows Helm 3.x chart schema.
#[allow(dead_code)] // description/keywords/home retained for future annotation emission
#[derive(Debug, Clone, Deserialize)]
pub struct ChartMetadata {
    /// Chart name (`name:` field). REQUIRED.
    pub name: String,
    /// SemVer version (`version:` field). REQUIRED.
    pub version: String,
    /// Chart type (`type: application | library`). Defaults to
    /// `"application"` when omitted (Helm convention).
    #[serde(default = "default_chart_type", rename = "type")]
    pub chart_type: String,
    /// Application version (`appVersion:` — the version of the app
    /// packaged by the chart). Optional.
    #[serde(default, rename = "appVersion")]
    pub app_version: Option<String>,
    /// Dependencies declared in Chart.yaml, as written. Spec 1993 (#2107):
    /// each entry is read on its own (`read_dependencies`), so one that
    /// cannot be read loses only itself, not the chart.
    #[serde(default)]
    pub dependencies: Vec<serde_yaml::Value>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub home: Option<String>,
}

fn default_chart_type() -> String {
    "application".to_string()
}

impl ChartMetadata {
    /// Spec 1993 (#2107): the dependencies that can be read, and each one
    /// that cannot, as written (for its C341 record).
    pub fn read_dependencies(&self) -> (Vec<ChartDep>, Vec<String>) {
        let mut read = Vec::new();
        let mut unreadable = Vec::new();
        for entry in &self.dependencies {
            match serde_yaml::from_value::<ChartDep>(entry.clone()) {
                Ok(dep) => read.push(dep),
                Err(_) => unreadable.push(
                    serde_yaml::to_string(entry).map(|t| t.trim().to_string()).unwrap_or_default(),
                ),
            }
        }
        (read, unreadable)
    }
}

/// A Chart.yaml `dependencies[]` entry OR a Chart.lock locked-
/// resolution entry.
#[derive(Debug, Clone, Deserialize)]
pub struct ChartDep {
    /// Dep chart name. REQUIRED.
    pub name: String,
    /// Dep chart version. Spec 1993 (#2107): optional, as Helm reads it
    /// (Helm 4.3.2 lists such a dependency with an empty version;
    /// `specs/1993-component-names/measurements/helm-accepts.md`).
    #[serde(default)]
    pub version: Option<String>,
    /// Dep repository — URL or `@`-prefixed alias. Modern charts always
    /// set this; legacy charts may omit.
    #[serde(default)]
    pub repository: Option<String>,
    /// Optional dependency alias. When present, takes precedence over
    /// `repository` for the PURL `<namespace>` segment.
    #[serde(default)]
    pub alias: Option<String>,
    /// Conditional-inclusion expression (not evaluated in m188).
    #[serde(default)]
    pub condition: Option<String>,
}

/// Deserialized `Chart.lock`. Scoped to locked resolutions.
#[allow(dead_code)] // digest/generated retained for future integrity-check work
#[derive(Debug, Clone, Deserialize)]
pub struct ChartLock {
    #[serde(default)]
    pub dependencies: Vec<ChartDep>,
    /// SHA-256 digest of the dependencies block (Helm-internal
    /// integrity check; not verified in m188).
    #[serde(default)]
    pub digest: Option<String>,
    #[serde(default)]
    pub generated: Option<String>,
}

// -----------------------------------------------------------------
// Milestone 188 (#455) — Image-reference types.
// -----------------------------------------------------------------

/// An image reference extracted from a template file, before PURL
/// construction.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImageRef {
    /// The exact string extracted (post-regex, pre-normalization).
    pub raw: String,
    /// Classification driving PURL type selection per research §R2.
    pub kind: ImageRefKind,
    /// The source template path this ref came from (relative to chart
    /// root). Multiple occurrences of the same ref emit multiple
    /// `PackageDbEntry` records (one per occurrence); the resolver's
    /// `ResolutionEvidence.occurrences` dedupes downstream per F4
    /// analyze-report remediation.
    pub source_path: String,
}

/// Classification of an image reference for PURL type selection.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ImageRefKind {
    /// Ref contains a `sha256:<hex>` digest → `pkg:oci/...`.
    Digested {
        image: String,
        digest: String,
    },
    /// Ref contains a `:<tag>` version marker → `pkg:docker/...`.
    /// Docker Hub's `library/` prefix added for unqualified refs.
    Tagged {
        image: String,
        tag: String,
    },
    /// Ref contains one or more `{{ ... }}` blocks. Spec 1993 (#2109): it
    /// names no image until rendered, so it is a C341 record
    /// (`helm-image-templated`), not a component.
    TemplatePlaceholder,
}

// -----------------------------------------------------------------
// Milestone 188 (#455) — Intermediate component + error types.
// -----------------------------------------------------------------

/// Intermediate helm-reader emission before conversion to
/// `PackageDbEntry`.
#[allow(dead_code)] // chart_type/app_version/alias/condition retained for future annotation work
#[derive(Debug)]
pub enum HelmComponent {
    /// The chart itself — Chart.yaml top-level entry.
    Chart {
        name: String,
        version: String,
        chart_type: String,
        app_version: Option<String>,
        source_file: String,
    },
    /// A declared chart dep (from Chart.yaml) or locked chart dep
    /// (from Chart.lock — takes precedence per FR-004).
    ChartDep {
        name: String,
        /// Spec 1993 (#2107): `None` when neither `Chart.yaml` nor
        /// `Chart.lock` gives one.
        version: Option<String>,
        repo: String,
        source_kind: ChartDepSource,
        alias: Option<String>,
        condition: Option<String>,
        /// Spec 1993 (FR-010): the file the version came from.
        source_file: String,
    },
    /// Image reference extracted from a template file.
    Image {
        image_ref: ImageRef,
    },
}

/// Which source file supplied this chart-dep entry.
#[derive(Debug, Clone, Copy)]
pub enum ChartDepSource {
    ChartYaml,
    /// Chart.lock authoritative per FR-004.
    ChartLock,
    /// Recursive descent through `charts/*.tgz` per FR-005.
    ChartsTarball,
}

/// Errors surfaced by helm parsing. Distinct from anyhow so the caller
/// can pattern-match specific failure classes for WARN vs error
/// dispatch.
#[derive(Debug, thiserror::Error)]
pub enum HelmParseError {
    #[error("failed to read Chart.yaml at {path}: {source}")]
    ChartYamlRead {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse Chart.yaml at {path}: {source}")]
    ChartYamlParse {
        path: String,
        #[source]
        source: serde_yaml::Error,
    },
    #[error("failed to parse Chart.lock at {path}: {source}")]
    #[allow(dead_code)] // wired in T009 (US1 impl)
    ChartLockParse {
        path: String,
        #[source]
        source: serde_yaml::Error,
    },
    #[error("failed to process subchart tarball at {path}: {reason}")]
    #[allow(dead_code)] // wired in T012 (US1 impl)
    SubchartTarballFailed { path: String, reason: String },
    #[error("--helm-chart tarball {path} extraction failed: {reason}")]
    #[allow(dead_code)] // wired in T016 (US1 impl)
    HelmChartTarballInvalid { path: String, reason: String },
}

// -----------------------------------------------------------------
// Milestone 188 (#455) — CLI-mode enum + entry point.
// -----------------------------------------------------------------

/// Milestone 188 (#455) — Helm reader entry point.
///
/// Auto-detects a Helm chart at `<rootfs>/Chart.yaml` (research §R1);
/// when absent, returns `Ok(vec![])` — non-Helm scans see zero drift
/// per FR-016 / SC-005 byte-identity guarantee.
///
/// Sequence when a chart is detected:
///   1. Phase A — parse `Chart.yaml` + `Chart.lock` + recursive
///      `charts/*.tgz` subcharts.
///   2. Phase B (or C under `HelmRenderMode::OptIn`) — extract image
///      refs from `templates/*.yaml` + `crds/*.yaml`.
///   3. Phase D — convert `HelmComponent`s to `PackageDbEntry`s.
///
/// Sequence:
///   1. Phase A — parse `Chart.yaml` + `Chart.lock` + recursive
///      `charts/*.tgz` subcharts.
///   2. Phase B (or C under `HelmRenderMode::OptIn`) — extract image
///      refs from `templates/*.yaml` + `crds/*.yaml`.
///   3. Phase D — convert `HelmComponent`s to `PackageDbEntry`s.
#[allow(dead_code)] // wired into read_all in T016
///
/// The chart at `rootfs`: its components and how its image references
/// were extracted. `Ok(None)` when there is no `Chart.yaml` there. An
/// error is the root chart's own `Chart.yaml` being unreadable or
/// unparsable; a lock file or packaged subchart that cannot be read is
/// logged and skipped, and a failed render falls back to the unrendered
/// result (`specs/1697-last-four-readers/measurements/helm-errors.md`).
pub fn read(
    rootfs: &Path,
    options: &HelmOptions,
) -> Result<Option<HelmRead>, HelmParseError> {
    read_chart(rootfs, rootfs, "", options)
}

/// Spec 2013 (#2108): the chart at `chart_dir`, which is `origin` (`""`, or
/// `<dir>/` ending in a slash) below the scan root `root`.
fn read_chart(
    root: &Path,
    chart_dir: &Path,
    origin: &str,
    options: &HelmOptions,
) -> Result<Option<HelmRead>, HelmParseError> {
    let rootfs = chart_dir;
    let chart_yaml_path = rootfs.join("Chart.yaml");
    // Auto-detect gate per research §R1. Non-Helm scans see zero drift
    // (FR-016 / SC-005 byte-identity guarantee).
    if !chart_yaml_path.is_file() {
        return Ok(None);
    }

    // Phase A — chart-level enumeration.
    let mut unnamed = Vec::new();
    let mut lost = Vec::new();
    // Spec 1996 (D4): the subcharts' own template images, for the
    // unrendered read (`helm template` renders subcharts itself).
    let mut subchart_images = Vec::new();
    let mut components = read_chart_at(rootfs, root, 0, origin, &mut unnamed, &mut lost, &mut subchart_images)?;

    // Phase B or C — line-based OR rendered image-ref extraction per
    // m188 contracts/extraction-pipeline.md §Phase C flow diagram.
    // Milestone 203 (#553): `HelmRenderMode::OptIn` triggers the
    // rendered subprocess path via `extract_image_refs_rendered`.
    // Every failure class (BinaryNotFound, NonZeroExit, Timeout,
    // IoError) falls back to `extract_image_refs_unrendered` with a
    // WARN log per FR-007 + Constitution Principle III.
    let (image_refs, extraction_mode) = match options.render {
        HelmRenderMode::OptIn => {
            let timeout = options.timeout;
            match extract_image_refs_rendered(rootfs, timeout) {
                Ok(refs) => (refs, HelmExtractionMode::Rendered),
                Err(e) => {
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::helm",
                        error = %e,
                        chart_dir = %rootfs.display(),
                        "helm-render failed; falling back to unrendered extraction"
                    );
                    // Spec 1994 (#1864): the rendered images are lost.
                    lost.push(HelmLoss::RenderFailed(format!("{origin}Chart.yaml")));
                    let mut refs = extract_image_refs_unrendered(rootfs, origin, &mut lost);
                    refs.append(&mut subchart_images);
                    (refs, HelmExtractionMode::Unrendered)
                }
            }
        }
        HelmRenderMode::Off => {
            let mut refs = extract_image_refs_unrendered(rootfs, origin, &mut lost);
            refs.append(&mut subchart_images);
            (refs, HelmExtractionMode::Unrendered)
        }
    };
    // Spec 1993 (#2109): a templated reference names no image, so it is a
    // C341 record with its template's path; the rest are components.
    for r in image_refs {
        if matches!(r.kind, ImageRefKind::TemplatePlaceholder) {
            unnamed.push(waybill_catalog::identity_records::UnnamedDeclaration {
                file: r.source_path.replace('\\', "/"),
                declaration: r.raw,
                reason: waybill_catalog::identity_records::UnnamedReason::HelmImageTemplated,
            });
        } else {
            components.push(HelmComponent::Image { image_ref: r });
        }
    }

    // Phase D — the extraction mode travels with the entries; `read_all`
    // copies it to the scan's diagnostics for the document-scope
    // annotation.
    let owners = chart_owners(&components, origin, root);
    Ok(Some(HelmRead { entries: components_to_package_db_entries(components, &owners), mode: extraction_mode, unnamed, lost }))
}

/// Spec 2013 (#2108, D2): for each component, the index of the chart that
/// declares it: a chart's dependencies (by the directory of the `Chart.yaml`
/// or `Chart.lock` they came from), its subcharts (the chart whose directory
/// is the longest one above theirs) and its images (the same, by template
/// path; a rendered image is the rendered chart's). `None` for the chart
/// read, which the subject depends on.
fn chart_owners(components: &[HelmComponent], origin: &str, root: &Path) -> Vec<Option<usize>> {
    let relative = |p: &str| -> String {
        let path = Path::new(p);
        path.strip_prefix(root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| p.replace('\\', "/"))
    };
    let dir_of = |rel: &str| -> String { rel.rfind('/').map(|i| rel[..=i].to_string()).unwrap_or_default() };
    let charts: Vec<(usize, String)> = components
        .iter()
        .enumerate()
        .filter_map(|(i, c)| match c {
            HelmComponent::Chart { source_file, .. } => Some((i, dir_of(&relative(source_file)))),
            _ => None,
        })
        .collect();
    let top = charts.iter().find(|(_, dir)| dir == origin).map(|(i, _)| *i);
    let enclosing = |path: &str, strict: bool| -> Option<usize> {
        charts
            .iter()
            .filter(|(_, dir)| path.starts_with(dir.as_str()) && !(strict && dir == path))
            .max_by_key(|(_, dir)| dir.len())
            .map(|(i, _)| *i)
    };
    components
        .iter()
        .enumerate()
        .map(|(i, c)| match c {
            HelmComponent::Chart { .. } if Some(i) == top => None,
            HelmComponent::Chart { source_file, .. } => enclosing(&dir_of(&relative(source_file)), true),
            HelmComponent::ChartDep { source_file, .. } => {
                let dir = dir_of(&relative(source_file));
                charts.iter().find(|(_, d)| *d == dir).map(|(i, _)| *i)
            }
            HelmComponent::Image { image_ref } if image_ref.source_path == RENDERED_SOURCE_PATH => top,
            HelmComponent::Image { image_ref } => enclosing(&image_ref.source_path.replace('\\', "/"), false),
        })
        .collect()
}

/// Spec 1994 (#1864): a part of a chart the read lost; the rest is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelmLoss {
    /// A `Chart.lock` or packaged subchart that could not be read, by its
    /// scan-root-relative path (`charts/<name>.tgz!/<dir>/Chart.lock` inside
    /// a subchart).
    UnreadableEntry(String),
    /// A requested `--helm-render` failed and the chart was read unrendered,
    /// by its `Chart.yaml`'s scan-root-relative path (spec 2013).
    RenderFailed(String),
    /// Spec 2007 (#2156): a chart at the subchart depth cap whose own
    /// subcharts were not read, by its `Chart.yaml`'s scan-root-relative path.
    LimitReached(String),
}

/// Spec 1993: what the Helm reader read at a chart: its entries, how its
/// image references were extracted, and what it could not name (C341).
pub struct HelmRead {
    pub entries: Vec<PackageDbEntry>,
    pub mode: HelmExtractionMode,
    pub unnamed: Vec<waybill_catalog::identity_records::UnnamedDeclaration>,
    pub lost: Vec<HelmLoss>,
}

/// Milestone 188 (#455) — result-side classification of Helm
/// image-extraction fidelity for the document-scope
/// `waybill:image-extraction-completeness` annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelmExtractionMode {
    /// US2 default — line-based regex over unrendered `templates/*.yaml`.
    /// Templated image refs (`{{ .Values.image.tag }}`) emit with
    /// `waybill:image-ref-unresolved = "true"` markers.
    Unrendered,
    /// US3 opt-in — `helm template` shell-out succeeded. All Values
    /// placeholders resolved to concrete image strings. Wired by
    /// milestone 203 (#553).
    Rendered,
}

impl HelmExtractionMode {
    /// Wire-format string for the `waybill:image-extraction-completeness`
    /// document-scope annotation across CDX 1.6 / SPDX 2.3 / SPDX 3.
    /// Milestone 204 (#554). Determinism-critical — MUST match the
    /// values in the m071 parity catalog row C123 exactly.
    pub fn as_wire_str(&self) -> &'static str {
        match self {
            HelmExtractionMode::Unrendered => "partial",
            HelmExtractionMode::Rendered => "full",
        }
    }
}

/// Spec 1697: how the chart's image references were extracted. Internal:
/// `read_all` copies it into the scan's diagnostics.
pub static EXTRACTION_MODE: waybill_catalog::facts::FactDecl<HelmExtractionMode> =
    waybill_catalog::facts::FactDecl {
        id: "helm-extraction-mode",
        rule: waybill_catalog::facts::Rule::KeepFirst,
        to_json: None,
    };

/// Spec 1723 (C123): how the chart's image references were extracted, as
/// the document's `partial`/`full` completeness row. Present iff the Helm
/// reader ran. It describes the scan's chart, so an archive member's is
/// dropped and counted.
pub const ANN_IMAGE_EXTRACTION_COMPLETENESS: &str = "waybill:image-extraction-completeness";

pub static EXTRACTION_MODE_DOC: waybill_catalog::facts::DocumentFact<HelmExtractionMode> =
    waybill_catalog::facts::DocumentFact {
        id: "helm-extraction-mode",
        keys: &[ANN_IMAGE_EXTRACTION_COMPLETENESS],
        rows: |mode| {
            vec![waybill_catalog::facts::Row::new(ANN_IMAGE_EXTRACTION_COMPLETENESS, serde_json::json!(mode.as_wire_str()))]
        },
        across: waybill_catalog::facts::Across::ParentOnly,
        rebase: None,
    };

/// Spec 1697: this reader as a cataloger. The one way a scan runs it.
pub struct HelmCataloger;

impl waybill_catalog::catalog::Cataloger for HelmCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("helm"), Ecosystem("docker"), Ecosystem("oci"), Tier("design"), Evidence("archive"), Evidence("manifest")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        waybill_catalog::walk_registry::ReaderId::HELM
    }

    /// Charts, tagged images and digested images.
    fn covers(&self) -> &'static [&'static str] {
        &["helm", "docker", "oci"]
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<waybill_catalog::walk_registry::ReaderRegistration> {
        // Spec 2013 (#2108, D1): every `Chart.yaml` the walker finds, so the
        // charts below the scan root are read too.
        Ok(waybill_catalog::walk_registry::ReaderRegistration {
            reader_id: self.id(),
            patterns: waybill_catalog::walk_registry::globset_from_patterns(&["**/Chart.yaml"])?,
            state: Some(std::sync::Arc::new(std::sync::Mutex::new(Vec::<std::path::PathBuf>::new()))),
            on_file: Some(on_chart_yaml),
            on_dir: None,
            descend_into: None,
        })
    }

    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        registration: &waybill_catalog::walk_registry::ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        let found = registration
            .state
            .as_ref()
            .and_then(|s| s.downcast_ref::<std::sync::Mutex<Vec<std::path::PathBuf>>>())
            .map(|m| std::mem::take(&mut *m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)))
            .unwrap_or_default();
        match read(ctx.root, ctx.helm).map(|root_chart| with_repository_charts(root_chart, ctx.root, &found, ctx.helm)) {
            Ok(Some(HelmRead { entries, mode, unnamed, lost })) => {
                let mut output = waybill_catalog::catalog::CatalogOutput::from_entries(entries).with_fact(&EXTRACTION_MODE, mode);
                // Spec 1994 (#1864): what the read lost, beside what it read.
                for loss in lost {
                    use waybill_catalog::catalog::PartialLoss;
                    output = match loss {
                        HelmLoss::UnreadableEntry(rel) => output.with_partial_loss(PartialLoss::UNREADABLE_ENTRY, ctx.root.join(rel)),
                        HelmLoss::RenderFailed(rel) => output.with_partial_loss(PartialLoss::RENDER_FAILED, ctx.root.join(rel)),
                        HelmLoss::LimitReached(rel) => output.with_partial_loss(PartialLoss::LIMIT_REACHED, ctx.root.join(rel)),
                    };
                }
                // Spec 1993: C341, counted by `declarations-unread: N helm`.
                Ok(if unnamed.is_empty() {
                    output
                } else {
                    output.with_fact(&waybill_catalog::identity_records::UNNAMED_DECLARATIONS, unnamed)
                })
            }
            Ok(None) => Ok(waybill_catalog::catalog::CatalogOutput::default()),
            // The root chart is there and could not be read: recorded in
            // the document (spec 1697, #1865). It was one warning and an
            // empty result.
            Err(e) => {
                let path = match &e {
                    HelmParseError::ChartYamlRead { path, .. }
                    | HelmParseError::ChartYamlParse { path, .. }
                    | HelmParseError::ChartLockParse { path, .. }
                    | HelmParseError::SubchartTarballFailed { path, .. }
                    | HelmParseError::HelmChartTarballInvalid { path, .. } => path.clone(),
                };
                Err(waybill_catalog::catalog::CatalogError::recoverable(
                    waybill_catalog::catalog::Reason::UnreadableInput,
                    format!("the Helm chart could not be read: {e}"),
                )
                .at(path))
            }
        }
    }
}

/// Spec 2013 (D1): the walker's `Chart.yaml` files, collected for `finalize`.
fn on_chart_yaml(path: &Path, ctx: &waybill_catalog::walk_registry::SharedWalkerContext<'_>) {
    if path.file_name().and_then(|n| n.to_str()) != Some("Chart.yaml") {
        return;
    }
    if let Some(state) = ctx.state::<std::sync::Mutex<Vec<std::path::PathBuf>>>(waybill_catalog::walk_registry::ReaderId::HELM) {
        state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(path.to_path_buf());
    }
}

/// Spec 2013 (#2108, D1): the directories below the scan root holding a
/// chart of the repository, as `/`-separated relative paths ending in `/`.
/// A chart's own `charts/` directory holds its subcharts, which its read
/// reads; a directory outside the scan root is never one.
fn repository_chart_dirs(root: &Path, found: &[std::path::PathBuf]) -> Vec<String> {
    let Ok(canonical_root) = std::fs::canonicalize(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<String> = found
        .iter()
        .filter_map(|chart_yaml| {
            let dir = std::fs::canonicalize(chart_yaml.parent()?).ok()?;
            let rel = dir.strip_prefix(&canonical_root).ok()?;
            let rel = rel.to_string_lossy().replace('\\', "/");
            (!rel.is_empty()).then(|| format!("{rel}/"))
        })
        .collect();
    dirs.sort();
    dirs.dedup();
    let all = dirs.clone();
    dirs.retain(|d| {
        let is_root_subchart = d.starts_with("charts/") && root.join("Chart.yaml").is_file();
        !is_root_subchart && !all.iter().any(|other| d.starts_with(&format!("{other}charts/")))
    });
    dirs
}

/// Spec 2013 (D1, D3): the root chart's read with each chart below the root
/// added. A chart below the root that cannot be read is a loss at its
/// `Chart.yaml`, and the rest are read. The extraction mode is `Rendered`
/// only when every chart was rendered.
fn with_repository_charts(root_chart: Option<HelmRead>, root: &Path, found: &[std::path::PathBuf], options: &HelmOptions) -> Option<HelmRead> {
    let mut all = root_chart;
    for origin in repository_chart_dirs(root, found) {
        let chart = match read_chart(root, &root.join(&origin), &origin, options) {
            Ok(Some(chart)) => chart,
            Ok(None) => continue,
            Err(e) => {
                tracing::warn!(target: "waybill::scan_fs::package_db::helm", chart = %origin, error = %e, "a Helm chart below the scan root could not be read; the others are read");
                HelmRead { entries: Vec::new(), mode: HelmExtractionMode::Unrendered, unnamed: Vec::new(), lost: vec![HelmLoss::UnreadableEntry(format!("{origin}Chart.yaml"))] }
            }
        };
        all = Some(match all {
            None => chart,
            Some(mut acc) => {
                acc.entries.extend(chart.entries);
                acc.unnamed.extend(chart.unnamed);
                acc.lost.extend(chart.lost);
                if matches!(chart.mode, HelmExtractionMode::Unrendered) {
                    acc.mode = HelmExtractionMode::Unrendered;
                }
                acc
            }
        });
    }
    all
}

// -----------------------------------------------------------------
// Phase A — chart-level enumeration.
// -----------------------------------------------------------------

/// Parse `<chart_dir>/Chart.yaml` into `ChartMetadata`.
fn parse_chart_yaml(chart_dir: &Path) -> Result<ChartMetadata, HelmParseError> {
    let path = chart_dir.join("Chart.yaml");
    let path_display = path.to_string_lossy().into_owned();
    let content = std::fs::read_to_string(&path).map_err(|source| {
        HelmParseError::ChartYamlRead {
            path: path_display.clone(),
            source,
        }
    })?;
    serde_yaml::from_str(&content).map_err(|source| HelmParseError::ChartYamlParse {
        path: path_display,
        source,
    })
}

/// Parse `<chart_dir>/Chart.lock` if present. Returns `Ok(None)` when the
/// file is absent (this is normal — no chart lock). On a read or parse
/// failure, log WARN and return `Err(())` per contracts §Phase A: the chart
/// is read from Chart.yaml alone, and the caller records the loss (spec
/// 1994, #1864).
fn parse_chart_lock(chart_dir: &Path) -> Result<Option<ChartLock>, ()> {
    let path = chart_dir.join("Chart.lock");
    if !path.is_file() {
        return Ok(None);
    }
    match std::fs::read_to_string(&path) {
        Ok(content) => match serde_yaml::from_str::<ChartLock>(&content) {
            Ok(lock) => Ok(Some(lock)),
            Err(e) => {
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::helm",
                    path = %path.display(),
                    error = %e,
                    "failed to parse Chart.lock; falling back to Chart.yaml-only version resolution"
                );
                Err(())
            }
        },
        Err(e) => {
            tracing::warn!(
                target: "waybill::scan_fs::package_db::helm",
                path = %path.display(),
                error = %e,
                "failed to read Chart.lock; falling back to Chart.yaml-only version resolution"
            );
            Err(())
        }
    }
}

/// Resolve a chart-dep's version per FR-004 precedence: Chart.lock
/// wins when it has a matching `(name, repository)` entry. Returns
/// `(version, source_kind)` for downstream `waybill:evidence-kind`
/// emission.
///
/// Spec 1993 (#2107): a lock entry without a version does not override
/// `Chart.yaml`; a dependency neither gives a version to is `None`.
fn resolve_chart_dep(dep: &ChartDep, lock: Option<&ChartLock>) -> (Option<String>, ChartDepSource) {
    if let Some(lock) = lock {
        for locked in &lock.dependencies {
            if locked.name == dep.name && locked.repository == dep.repository {
                if let Some(v) = &locked.version {
                    return (Some(v.clone()), ChartDepSource::ChartLock);
                }
            }
        }
    }
    (dep.version.clone(), ChartDepSource::ChartYaml)
}

/// Build a `pkg:helm/<namespace>/<name>@<version>` PURL. When
/// `repo_or_alias` is `None`, falls back to `pkg:generic/<name>@<version>`
/// with a WARN log per contracts §Phase A. The alias case (`@`-prefixed)
/// preserves the alias verbatim; URL case uses the host portion.
fn build_helm_purl(name: &str, version: &str, repo_or_alias: Option<&str>) -> Option<Purl> {
    // Spec 1984: an empty version is no version (no `@`).
    let at_version = if version.is_empty() { String::new() } else { format!("@{version}") };
    let namespace = match repo_or_alias {
        Some(s) if s.starts_with('@') => s.to_string(),
        Some(url) => match url::Url::parse(url) {
            Ok(u) => match u.host_str() {
                Some(host) => host.to_string(),
                None => {
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::helm",
                        %url,
                        %name,
                        "chart dep repository URL has no host; falling back to pkg:generic/"
                    );
                    return Purl::new(&format!("pkg:generic/{name}{at_version}")).ok();
                }
            },
            Err(_) => {
                // Not a URL and not `@`-prefixed — could be a bare
                // registry name (`bitnami`). Preserve verbatim.
                url.to_string()
            }
        },
        None => {
            tracing::warn!(
                target: "waybill::scan_fs::package_db::helm",
                %name,
                %version,
                "chart dep has no repository or alias; falling back to pkg:generic/"
            );
            return Purl::new(&format!("pkg:generic/{name}{at_version}")).ok();
        }
    };
    Purl::new(&format!("pkg:helm/{namespace}/{name}{at_version}")).ok()
}

/// Enumerate + emit HelmComponents for a chart directory at
/// `chart_dir`. `depth` tracks recursion into `charts/*.tgz` subcharts.
///
/// `origin` is the scan-root-relative prefix of this chart's directory (`""`
/// for the scanned chart, `charts/<name>.tgz!/<dir>/` for a packaged
/// subchart); `unnamed` gains a C341 record for each dependency entry that
/// cannot be read (spec 1993, #2107); `lost` gains each `Chart.lock` and
/// packaged subchart that cannot be read (spec 1994, #1864).
fn read_chart_at(
    chart_dir: &Path,
    root: &Path,
    depth: usize,
    origin: &str,
    unnamed: &mut Vec<waybill_catalog::identity_records::UnnamedDeclaration>,
    lost: &mut Vec<HelmLoss>,
    images: &mut Vec<ImageRef>,
) -> Result<Vec<HelmComponent>, HelmParseError> {
    let metadata = parse_chart_yaml(chart_dir)?;
    let lock = parse_chart_lock(chart_dir).unwrap_or_else(|()| {
        lost.push(HelmLoss::UnreadableEntry(format!("{origin}Chart.lock")));
        None
    });
    // Spec 1996 (#1869): files are named by where they sit in the scan root
    // (`root` + `origin`), not where a packaged subchart was unpacked.
    let chart_yaml_path = root.join(format!("{origin}Chart.yaml")).to_string_lossy().into_owned();
    let chart_lock_path = root.join(format!("{origin}Chart.lock")).to_string_lossy().into_owned();
    // Spec 1996 (D4): a subchart's own template images.
    if depth > 0 {
        images.extend(extract_image_refs_unrendered(chart_dir, origin, lost));
    }
    let (dependencies, unreadable) = metadata.read_dependencies();
    unnamed.extend(unreadable.into_iter().map(|declaration| {
        waybill_catalog::identity_records::UnnamedDeclaration {
            file: format!("{origin}Chart.yaml"),
            declaration,
            reason: waybill_catalog::identity_records::UnnamedReason::HelmDependencyUnreadable,
        }
    }));

    let mut components = Vec::new();

    // (a) Emit the chart itself.
    components.push(HelmComponent::Chart {
        name: metadata.name.clone(),
        version: metadata.version.clone(),
        chart_type: metadata.chart_type.clone(),
        app_version: metadata.app_version.clone(),
        source_file: chart_yaml_path.clone(),
    });

    // (b) For each declared dep, resolve version (Chart.lock wins) +
    // emit ChartDep.
    for dep in &dependencies {
        let (version, source_kind) = resolve_chart_dep(dep, lock.as_ref());
        let source_file = if matches!(source_kind, ChartDepSource::ChartLock) {
            chart_lock_path.clone()
        } else {
            chart_yaml_path.clone()
        };
        let repo = dep
            .alias
            .clone()
            .or_else(|| dep.repository.clone())
            .unwrap_or_default();
        components.push(HelmComponent::ChartDep {
            name: dep.name.clone(),
            version,
            repo,
            source_kind,
            alias: dep.alias.clone(),
            condition: dep.condition.clone(),
            source_file,
        });
    }

    // (c) Recurse into `charts/*.tgz` subcharts, and (spec 1996, #1871)
    // into `charts/<name>/` directories holding a `Chart.yaml`.
    if depth < MAX_CHART_RECURSION_DEPTH {
        let charts_dir = chart_dir.join("charts");
        if charts_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&charts_dir) {
                let mut paths: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).collect();
                paths.sort();
                for path in paths {
                    let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if path.is_dir() && path.join("Chart.yaml").is_file() {
                        let sub_origin = format!("{origin}charts/{file_name}/");
                        match read_chart_at(&path, root, depth + 1, &sub_origin, unnamed, lost, images) {
                            Ok(sub_components) => components.extend(sub_components),
                            Err(e) => {
                                tracing::warn!(
                                    target: "waybill::scan_fs::package_db::helm",
                                    path = %path.display(),
                                    error = %e,
                                    "failed to read subchart directory; parent chart continues"
                                );
                                lost.push(HelmLoss::UnreadableEntry(format!("{sub_origin}Chart.yaml")));
                            }
                        }
                        continue;
                    }
                    if path.extension().and_then(|e| e.to_str()) == Some("tgz") {
                        match process_subchart_tgz(&path, root, depth + 1, origin, unnamed, lost, images) {
                            Ok(sub_components) => components.extend(sub_components),
                            Err(e) => {
                                tracing::warn!(
                                    target: "waybill::scan_fs::package_db::helm",
                                    path = %path.display(),
                                    error = %e,
                                    "failed to process subchart tarball; parent chart continues"
                                );
                                lost.push(HelmLoss::UnreadableEntry(format!(
                                    "{origin}charts/{}",
                                    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                                )));
                            }
                        }
                    }
                }
            }
        }
    } else {
        // Spec 2007 (#2156, D7): the document says so when this chart has
        // subcharts, which are then not read.
        let has_subcharts = std::fs::read_dir(chart_dir.join("charts")).is_ok_and(|mut d| d.next().is_some());
        if has_subcharts {
            lost.push(HelmLoss::LimitReached(format!("{origin}Chart.yaml")));
        }
        tracing::warn!(
            target: "waybill::scan_fs::package_db::helm",
            depth = MAX_CHART_RECURSION_DEPTH,
            path = %chart_dir.display(),
            "chart-recursion depth cap reached; deeper subcharts skipped"
        );
    }

    Ok(components)
}

/// Extract a `charts/<subchart>.tgz` to a tempdir + recursively read
/// its content. Returns the HelmComponents from the subchart tree.
fn process_subchart_tgz(
    tgz_path: &Path,
    root: &Path,
    depth: usize,
    origin: &str,
    unnamed: &mut Vec<waybill_catalog::identity_records::UnnamedDeclaration>,
    lost: &mut Vec<HelmLoss>,
    images: &mut Vec<ImageRef>,
) -> Result<Vec<HelmComponent>, HelmParseError> {
    let tempdir = tempfile::Builder::new()
        .prefix("waybill-helm-subchart-")
        .tempdir()
        .map_err(|e| HelmParseError::SubchartTarballFailed {
            path: tgz_path.to_string_lossy().into_owned(),
            reason: format!("tempdir creation failed: {e}"),
        })?;
    let bytes = std::fs::read(tgz_path).map_err(|e| HelmParseError::SubchartTarballFailed {
        path: tgz_path.to_string_lossy().into_owned(),
        reason: format!("read failed: {e}"),
    })?;
    let gz = GzDecoder::new(std::io::Cursor::new(bytes));
    let mut archive = tar::Archive::new(gz);
    archive
        .unpack(tempdir.path())
        .map_err(|e| HelmParseError::SubchartTarballFailed {
            path: tgz_path.to_string_lossy().into_owned(),
            reason: format!("tar unpack failed: {e}"),
        })?;

    // Chart tarballs by convention wrap contents in a single top-level
    // dir named after the chart (e.g., `mychart-1.0.0.tgz` extracts
    // to `mychart/`). Find that dir.
    let sub_root = find_subchart_root(tempdir.path()).ok_or_else(|| {
        HelmParseError::SubchartTarballFailed {
            path: tgz_path.to_string_lossy().into_owned(),
            reason: "no Chart.yaml found at extracted root".to_string(),
        }
    })?;

    // Read the subchart. Mark all deps with source = ChartsTarball to
    // distinguish from primary-chart deps.
    let sub_origin = format!(
        "{origin}charts/{}!/{}/",
        tgz_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        sub_root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
    );
    let mut sub_components =
        read_chart_at(&sub_root, root, depth, &sub_origin, unnamed, lost, images).map_err(|e| HelmParseError::SubchartTarballFailed {
            path: tgz_path.to_string_lossy().into_owned(),
            reason: format!("recursive read failed: {e}"),
        })?;
    // Retag the source_kind on ChartDeps that came from THIS subchart's
    // Chart.yaml → ChartsTarball (since they're transitively packaged).
    for component in &mut sub_components {
        if let HelmComponent::ChartDep { source_kind, .. } = component {
            if matches!(source_kind, ChartDepSource::ChartYaml) {
                *source_kind = ChartDepSource::ChartsTarball;
            }
        }
    }
    Ok(sub_components)
}

/// Find the single top-level directory under `extracted` containing
/// `Chart.yaml`. Returns `None` if there are 0 or 2+ candidates.
/// Spec 1683 (research R2a): a subchart tarball the Helm reader opens
/// itself, `<chart>/charts/*.tgz` beside a `Chart.yaml`. The archive pass
/// leaves it to this reader.
pub fn is_subchart_archive(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()) == Some("tgz")
        && path
            .parent()
            .filter(|d| d.file_name().and_then(|n| n.to_str()) == Some("charts"))
            .and_then(Path::parent)
            .is_some_and(|chart| chart.join("Chart.yaml").is_file())
}

fn find_subchart_root(extracted: &Path) -> Option<std::path::PathBuf> {
    let entries = std::fs::read_dir(extracted).ok()?;
    let mut chart_dirs: Vec<std::path::PathBuf> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && path.join("Chart.yaml").is_file() {
            chart_dirs.push(path);
        }
    }
    if chart_dirs.len() == 1 {
        chart_dirs.pop()
    } else {
        None
    }
}

// -----------------------------------------------------------------
// Phase B — line-based image-ref extraction (US2).
// -----------------------------------------------------------------

/// Regex per contracts §Phase B. Captures leading whitespace, the
/// image value (may include `{{ ... }}` blocks), and an optional
/// trailing comment.
static IMAGE_REGEX: OnceLock<Regex> = OnceLock::new();

fn image_regex() -> &'static Regex {
    IMAGE_REGEX.get_or_init(|| {
        // Matches `image: <value>` at the start of a line, tolerating
        // YAML list-item prefixes (`- image: ...`), optional quoting
        // (single or double), Go-template blocks (`{{ ... }}`), and
        // trailing comments (`# ...`).
        Regex::new(
            r#"(?m)^\s*(?:-\s+)?image:\s*['"]?([^'"\s{]*(?:\{\{[^}]+\}\}[^'"\s]*)*)['"]?\s*(?:#.*)?$"#,
        )
        .expect("image ref regex compiles")
    })
}

/// Classify a raw image-ref string per research §R2. See `ImageRefKind`.
fn classify_image_ref(raw: &str) -> ImageRefKind {
    if raw.contains("{{") {
        // Templated: names no image until rendered (spec 1993, #2109).
        return ImageRefKind::TemplatePlaceholder;
    }
    // Digested — `@sha256:<hex>` shape.
    if let Some(at_pos) = raw.rfind('@') {
        let digest = &raw[at_pos + 1..];
        if digest.starts_with("sha256:") {
            let image = raw[..at_pos].to_string();
            return ImageRefKind::Digested {
                image: normalize_image_name(&image),
                digest: digest.to_string(),
            };
        }
    }
    // Tagged — `<name>:<tag>` shape (or bare `<name>` → tag=`latest`).
    if let Some(colon_pos) = raw.rfind(':') {
        let (name, tag) = raw.split_at(colon_pos);
        let tag = &tag[1..]; // strip the colon
        // Distinguish "port in URL" (registry.io:5000/foo:v1) from
        // "no tag" (registry.io:5000/foo). The last `:` splits at the
        // TAG boundary only if the substring AFTER it doesn't contain
        // `/`. If it does, the `:` is a port separator, and the ref
        // has no tag.
        if !tag.contains('/') && !tag.is_empty() {
            return ImageRefKind::Tagged {
                image: normalize_image_name(name),
                tag: tag.to_string(),
            };
        }
    }
    // No tag, no digest, no placeholder — Helm default is `latest`.
    ImageRefKind::Tagged {
        image: normalize_image_name(raw),
        tag: "latest".to_string(),
    }
}

/// Add Docker Hub's `library/` prefix for unqualified image names.
/// Qualified (`ghcr.io/foo/bar`, `docker.io/library/nginx`, etc.) →
/// preserve verbatim.
fn normalize_image_name(image: &str) -> String {
    // Qualified iff contains `/` (namespaced) OR contains `.` before
    // any `/` (registry host).
    let first_slash = image.find('/');
    let has_registry_host = match first_slash {
        Some(pos) => image[..pos].contains('.') || image[..pos].contains(':'),
        None => false,
    };
    if first_slash.is_some() && (has_registry_host || image.contains('/')) {
        // Already qualified (namespaced or has registry host).
        image.to_string()
    } else {
        // Unqualified — Docker Hub library convention.
        format!("library/{image}")
    }
}

/// Enumerate `templates/**/*.yaml`, `templates/**/*.yml`, `crds/*.yaml`,
/// `crds/*.yml`; extract `image:` refs; return `Vec<ImageRef>` with one
/// entry per (raw ref, source path) tuple. Dedup happens downstream at
/// the resolver level per F4 remediation — reader emits per-occurrence.
/// `prefix` is the chart's scan-root-relative directory (`""` for the
/// scanned chart, `charts/<file>.tgz!/<dir>/` or `charts/<name>/` for a
/// subchart, spec 1996), prepended to each reference's path; a template that
/// cannot be read goes to `lost` (spec 1996, #2156).
fn extract_image_refs_unrendered(chart_dir: &Path, prefix: &str, lost: &mut Vec<HelmLoss>) -> Vec<ImageRef> {
    let mut out = Vec::new();
    for subdir in ["templates", "crds"] {
        let target = chart_dir.join(subdir);
        if !target.is_dir() {
            continue;
        }
        collect_image_refs_recursive(&target, chart_dir, prefix, &mut out, lost);
    }
    out
}

fn collect_image_refs_recursive(
    dir: &Path,
    chart_root: &Path,
    prefix: &str,
    out: &mut Vec<ImageRef>,
    lost: &mut Vec<HelmLoss>,
) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_image_refs_recursive(&path, chart_root, prefix, out, lost);
            continue;
        }
        let is_yaml = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e == "yaml" || e == "yml")
            .unwrap_or(false);
        if !is_yaml {
            continue;
        }
        let rel = format!(
            "{prefix}{}",
            path.strip_prefix(chart_root).unwrap_or(&path).to_string_lossy()
        );
        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::helm",
                    path = %path.display(),
                    error = %e,
                    "helm template file unreadable; skipping"
                );
                // Spec 1996 (#2156): a part of the chart lost, recorded.
                lost.push(HelmLoss::UnreadableEntry(rel));
                continue;
            }
        };
        for caps in image_regex().captures_iter(&content) {
            if let Some(m) = caps.get(1) {
                let raw = m.as_str().trim().to_string();
                if raw.is_empty() {
                    continue;
                }
                let kind = classify_image_ref(&raw);
                out.push(ImageRef {
                    raw,
                    kind,
                    source_path: rel.clone(),
                });
            }
        }
    }
}

// -----------------------------------------------------------------
// Phase D — HelmComponent → PackageDbEntry conversion.
// -----------------------------------------------------------------

fn components_to_package_db_entries(components: Vec<HelmComponent>, owners: &[Option<usize>]) -> Vec<PackageDbEntry> {
    let mut out = Vec::new();
    // Spec 2013 (D2): the entry each component became, if any.
    let mut entry_of: Vec<Option<usize>> = Vec::new();
    for c in components {
        entry_of.push(None);
        let before = out.len();
        match c {
            HelmComponent::Chart {
                name,
                version,
                chart_type: _,
                app_version: _,
                source_file,
            } => {
                if let Ok(purl) = Purl::new(&format!("pkg:helm/local/{name}@{version}")) {
                    let mut extra: BTreeMap<String, serde_json::Value> = Default::default();
                    waybill_common::types::vocab::set_source_mechanism(&mut extra, waybill_common::types::vocab::SourceMechanism::HelmChartYaml);
                    out.push(build_helm_entry(
                        purl,
                        name,
                        version,
                        source_file,
                        waybill_common::types::vocab::EvidenceKind::HelmChartYaml,
                        extra,
                        REASON_CHART,
                    ));
                }
            }
            HelmComponent::ChartDep {
                name,
                version,
                repo,
                source_kind,
                alias: _,
                condition: _,
                source_file,
            } => {
                let repo_opt = if repo.is_empty() { None } else { Some(repo.as_str()) };
                // Spec 1984 (#2091): a `Chart.yaml` version is a constraint;
                // only an exact one is the package URL's version. A range
                // (`^1.2.0`, `1.2`) gives a versionless package URL, kept as
                // written in `requirement_ranges`. A lock's or tarball's
                // version is pinned.
                // Spec 1993 (#2107): no version at all is no version and no
                // range (not a range of `""`).
                let (version, ranges) = match (source_kind, version) {
                    (_, None) => (String::new(), Vec::new()),
                    (ChartDepSource::ChartYaml, Some(version)) => match waybill_catalog::version_requirement::exact(waybill_catalog::version_requirement::Grammar::Helm, &version) {
                        Some(v) => (v, Vec::new()),
                        None => (String::new(), vec![version]),
                    },
                    (_, Some(version)) => (version, Vec::new()),
                };
                if let Some(purl) = build_helm_purl(&name, &version, repo_opt) {
                    let mut extra: BTreeMap<String, serde_json::Value> = Default::default();
                    let (evidence_kind, mechanism) = match source_kind {
                        ChartDepSource::ChartYaml => (waybill_common::types::vocab::EvidenceKind::HelmChartYaml, waybill_common::types::vocab::SourceMechanism::HelmChartYaml),
                        ChartDepSource::ChartLock => (waybill_common::types::vocab::EvidenceKind::HelmChartLock, waybill_common::types::vocab::SourceMechanism::HelmChartLock),
                        ChartDepSource::ChartsTarball => (waybill_common::types::vocab::EvidenceKind::HelmChartYaml, waybill_common::types::vocab::SourceMechanism::HelmChartsTgz),
                    };
                    waybill_common::types::vocab::set_source_mechanism(&mut extra, mechanism);
                    if matches!(source_kind, ChartDepSource::ChartLock) {
                        extra.insert(
                            "waybill:helm-lock-authoritative".to_string(),
                            serde_json::Value::String("true".to_string()),
                        );
                    }
                    let mut entry = build_helm_entry(purl, name, version, source_file, evidence_kind, extra, REASON_DEPENDENCY);
                    entry.requirement_ranges = ranges;
                    out.push(entry);
                }
            }
            HelmComponent::Image { image_ref } => {
                let (purl_opt, extra) = image_ref_to_purl_and_annotations(&image_ref);
                if let Some(purl) = purl_opt {
                    let name = purl_display_name(&image_ref.kind);
                    let version = purl_display_version(&image_ref.kind);
                    let reason = if image_ref.source_path == RENDERED_SOURCE_PATH { REASON_IMAGE_RENDERED } else { REASON_IMAGE };
                    out.push(build_helm_entry(
                        purl,
                        name,
                        version,
                        image_ref.source_path,
                        waybill_common::types::vocab::EvidenceKind::HelmTemplateImageRef,
                        extra,
                        reason,
                    ));
                }
            }
        }
        if out.len() > before {
            if let Some(slot) = entry_of.last_mut() {
                *slot = Some(before);
            }
        }
    }
    for (i, owner) in owners.iter().enumerate() {
        let (Some(Some(from)), Some(Some(to))) = (owner.map(|o| entry_of.get(o).copied().flatten()), entry_of.get(i).copied()) else {
            continue;
        };
        let purl = out[to].purl.as_str().to_string();
        if from != to && !out[from].depends.contains(&purl) {
            out[from].depends.push(purl);
        }
    }
    out
}

fn image_ref_to_purl_and_annotations(
    image_ref: &ImageRef,
) -> (Option<Purl>, BTreeMap<String, serde_json::Value>) {
    let mut extra: BTreeMap<String, serde_json::Value> = Default::default();
    waybill_common::types::vocab::set_source_mechanism(&mut extra, waybill_common::types::vocab::SourceMechanism::HelmTemplateImageRef);
    let purl_str = match &image_ref.kind {
        ImageRefKind::Digested { image, digest } => {
            format!("pkg:oci/{image}@{digest}")
        }
        ImageRefKind::Tagged { image, tag } => {
            format!("pkg:docker/{image}@{tag}")
        }
        // Spec 1993 (#2109): split out in `read` as a C341 record.
        ImageRefKind::TemplatePlaceholder => return (None, extra),
    };
    (Purl::new(&purl_str).ok(), extra)
}

fn purl_display_name(kind: &ImageRefKind) -> String {
    match kind {
        ImageRefKind::Digested { image, .. } | ImageRefKind::Tagged { image, .. } => {
            image.clone()
        }
        ImageRefKind::TemplatePlaceholder => String::new(),
    }
}

fn purl_display_version(kind: &ImageRefKind) -> String {
    match kind {
        ImageRefKind::Digested { digest, .. } => digest.clone(),
        ImageRefKind::Tagged { tag, .. } => tag.clone(),
        ImageRefKind::TemplatePlaceholder => String::new(),
    }
}

/// The source path of an image reference read from `helm template` output.
const RENDERED_SOURCE_PATH: &str = "helm-template-rendered";

/// Spec 1993 (FR-010): why each kind of helm entry is design tier (C151).
/// Milestone 236 gave every entry the dependency's reason, the chart and its
/// images included.
const REASON_DEPENDENCY: &str = "unrendered Chart.yaml dependency; the dependency chart is not fetched";
const REASON_CHART: &str = "Helm chart read from Chart.yaml; a deployment manifest, not an installed package";
const REASON_IMAGE: &str = "image reference in an unrendered chart template; --helm-render disabled or unavailable";
const REASON_IMAGE_RENDERED: &str = "image reference in the rendered chart; the image itself is not read";

fn build_helm_entry(
    purl: Purl,
    name: String,
    version: String,
    source_path: String,
    evidence_kind: waybill_common::types::vocab::EvidenceKind,
    mut extra_annotations: BTreeMap<String, serde_json::Value>,
    reason: &str,
) -> PackageDbEntry {
    // Milestone 236 (C151): helm components always emit design-tier
    // (see `sbom_tier` below); each carries its kind's reason.
    extra_annotations.insert(
        "waybill:unresolved-reason".to_string(),
        serde_json::Value::String(reason.to_string()),
    );
    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name,
        version,
        arch: None,
        source_path,
        depends: Vec::new(),
        maintainer: None,
        licenses: Vec::new(),
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        buildinfo_status: None,
        evidence_kind: Some(evidence_kind),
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
        // Helm charts are declarative deployment manifests, not build
        // products. Design-tier per m122 convention.
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Design),
        shade_relocation: None,
        extra_annotations,
        binary_role: None,
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Spec 1723: C123's text, as the three emitters wrote it.
    #[test]
    fn s1723_extraction_mode_rows() {
        for (mode, wire) in [(HelmExtractionMode::Unrendered, "partial"), (HelmExtractionMode::Rendered, "full")] {
            let mut facts = waybill_catalog::facts::DocumentFacts::default();
            facts.insert(&EXTRACTION_MODE_DOC, mode);
            assert_eq!(
                facts.rows(&EXTRACTION_MODE_DOC),
                [waybill_catalog::facts::Row::new(ANN_IMAGE_EXTRACTION_COMPLETENESS, serde_json::json!(wire))]
            );
        }
    }

    // ── T007 US1 — chart-yaml + chart-lock unit tests ──

    #[test]
    fn chart_yaml_parses_minimal_shape() {
        let content = "name: hello\nversion: 1.0.0\n";
        let meta: ChartMetadata = serde_yaml::from_str(content).unwrap();
        assert_eq!(meta.name, "hello");
        assert_eq!(meta.version, "1.0.0");
        assert_eq!(meta.chart_type, "application"); // default
        assert!(meta.dependencies.is_empty());
    }

    #[test]
    fn chart_yaml_parses_full_shape() {
        let content = r#"
apiVersion: v2
name: myapp
version: 1.2.3
appVersion: "2.0.0"
type: application
description: A test chart
keywords:
  - kubernetes
  - test
home: https://example.com
dependencies:
  - name: postgres
    version: 11.0.0
    repository: https://charts.bitnami.com/bitnami
  - name: redis
    version: 17.0.0
    repository: "@bitnami"
    alias: cache
    condition: cache.enabled
"#;
        let meta: ChartMetadata = serde_yaml::from_str(content).unwrap();
        assert_eq!(meta.name, "myapp");
        assert_eq!(meta.app_version.as_deref(), Some("2.0.0"));
        assert_eq!(meta.keywords, vec!["kubernetes", "test"]);
        let (deps, unreadable) = meta.read_dependencies();
        assert_eq!(deps.len(), 2);
        assert!(unreadable.is_empty());
        assert_eq!(deps[1].alias.as_deref(), Some("cache"));
    }

    /// Spec 1993 (#2107): each dependency entry is read on its own; a
    /// missing `version` is `None`, and an entry with no `name`, or one that
    /// is not a mapping, is reported as written while the rest are read.
    #[test]
    fn s1993_dependencies_are_read_one_at_a_time() {
        let content = "name: c\nversion: 1.0.0\ndependencies:\n  - name: nover\n    repository: https://example.invalid/charts\n  - repository: https://example.invalid/charts\n    version: 1.0.0\n  - just-a-string\n  - name: withver\n    version: 2.0.0\n";
        let meta: ChartMetadata = serde_yaml::from_str(content).unwrap();
        let (deps, unreadable) = meta.read_dependencies();
        let names: Vec<(&str, Option<&str>)> = deps.iter().map(|d| (d.name.as_str(), d.version.as_deref())).collect();
        assert_eq!(names, vec![("nover", None), ("withver", Some("2.0.0"))]);
        assert_eq!(unreadable.len(), 2, "{unreadable:?}");
        assert!(unreadable[0].contains("repository: https://example.invalid/charts"), "{unreadable:?}");
        assert_eq!(unreadable[1], "just-a-string");
    }

    /// Spec 1993 (#2107): a lock entry without a version does not override
    /// `Chart.yaml`, and a dependency neither versions stays unversioned.
    #[test]
    fn s1993_a_lock_entry_without_a_version_does_not_override() {
        let dep = |v: Option<&str>| ChartDep {
            name: "nover".to_string(),
            version: v.map(str::to_string),
            repository: Some("https://example.invalid/charts".to_string()),
            alias: None,
            condition: None,
        };
        let lock = ChartLock { dependencies: vec![dep(None)], digest: None, generated: None };
        let (v, source) = resolve_chart_dep(&dep(Some("1.0.0")), Some(&lock));
        assert_eq!(v.as_deref(), Some("1.0.0"));
        assert!(matches!(source, ChartDepSource::ChartYaml));
        let (v, _) = resolve_chart_dep(&dep(None), Some(&lock));
        assert_eq!(v, None);
    }

    #[test]
    fn chart_lock_takes_precedence_over_chart_yaml() {
        let dep = ChartDep {
            name: "postgres".to_string(),
            version: Some("11.0.0".to_string()),
            repository: Some("https://charts.bitnami.com/bitnami".to_string()),
            alias: None,
            condition: None,
        };
        let lock = ChartLock {
            dependencies: vec![ChartDep {
                name: "postgres".to_string(),
                version: Some("11.9.5".to_string()),
                repository: Some("https://charts.bitnami.com/bitnami".to_string()),
                alias: None,
                condition: None,
            }],
            digest: None,
            generated: None,
        };
        let (version, source) = resolve_chart_dep(&dep, Some(&lock));
        assert_eq!(version.as_deref(), Some("11.9.5"));
        assert!(matches!(source, ChartDepSource::ChartLock));
    }

    #[test]
    fn resolve_chart_dep_falls_back_to_yaml_when_no_lock_match() {
        let dep = ChartDep {
            name: "postgres".to_string(),
            version: Some("11.0.0".to_string()),
            repository: Some("https://charts.bitnami.com/bitnami".to_string()),
            alias: None,
            condition: None,
        };
        let (version, source) = resolve_chart_dep(&dep, None);
        assert_eq!(version.as_deref(), Some("11.0.0"));
        assert!(matches!(source, ChartDepSource::ChartYaml));
    }

    #[test]
    fn chart_dep_with_url_repo_produces_correct_purl() {
        let purl = build_helm_purl(
            "nginx",
            "13.0.0",
            Some("https://charts.bitnami.com/bitnami"),
        )
        .unwrap();
        assert_eq!(purl.as_str(), "pkg:helm/charts.bitnami.com/nginx@13.0.0");
    }

    #[test]
    fn chart_dep_with_alias_repo_uses_alias() {
        let purl = build_helm_purl("nginx", "13.0.0", Some("@bitnami")).unwrap();
        assert!(purl.as_str().contains("@bitnami"));
        assert!(purl.as_str().contains("nginx@13.0.0"));
    }

    #[test]
    fn chart_dep_with_no_repo_falls_back_to_generic() {
        let purl = build_helm_purl("nginx", "13.0.0", None).unwrap();
        assert_eq!(purl.as_str(), "pkg:generic/nginx@13.0.0");
    }

    // ── T018 US2 — image-ref regex + classification unit tests ──

    #[test]
    fn image_ref_regex_extracts_tagged() {
        let content = "        image: nginx:1.27.0\n";
        let caps = image_regex().captures(content).unwrap();
        assert_eq!(&caps[1], "nginx:1.27.0");
        let kind = classify_image_ref("nginx:1.27.0");
        assert!(matches!(kind, ImageRefKind::Tagged { .. }));
    }

    #[test]
    fn image_ref_regex_extracts_digested() {
        let raw = "nginx@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let content = format!("      image: {raw}\n");
        let caps = image_regex().captures(&content).unwrap();
        assert_eq!(&caps[1], raw);
        let kind = classify_image_ref(raw);
        assert!(matches!(kind, ImageRefKind::Digested { .. }));
    }

    #[test]
    fn image_ref_regex_extracts_placeholder() {
        let raw = "{{ .Values.image.repository }}:{{ .Values.image.tag }}";
        let content = format!("      image: \"{raw}\"\n");
        let caps = image_regex().captures(&content).unwrap();
        assert_eq!(&caps[1], raw);
        let kind = classify_image_ref(raw);
        assert!(matches!(kind, ImageRefKind::TemplatePlaceholder));
    }

    #[test]
    fn image_ref_extracts_mixed_placeholder_and_literal() {
        let raw = "registry.example.com/{{ .Values.image.name }}:v1.2.3";
        let kind = classify_image_ref(raw);
        assert!(matches!(kind, ImageRefKind::TemplatePlaceholder));
    }

    /// Spec 1993 (#2109): a templated reference builds no package URL.
    #[test]
    fn s1993_a_templated_reference_has_no_purl() {
        let r = ImageRef {
            raw: "{{ .Values.repo }}:1.0".to_string(),
            kind: ImageRefKind::TemplatePlaceholder,
            source_path: "templates/x.yaml".to_string(),
        };
        assert!(image_ref_to_purl_and_annotations(&r).0.is_none());
    }

    #[test]
    fn image_ref_regex_handles_quoted_and_unquoted() {
        let unquoted = "      image: nginx:1.27.0\n";
        let quoted = "      image: \"nginx:1.27.0\"\n";
        assert_eq!(image_regex().captures(unquoted).unwrap()[1].to_string(), "nginx:1.27.0");
        assert_eq!(image_regex().captures(quoted).unwrap()[1].to_string(), "nginx:1.27.0");
    }

    #[test]
    fn image_ref_regex_handles_trailing_comments() {
        let content = "      image: nginx:1.27.0  # deploy target\n";
        let caps = image_regex().captures(content).unwrap();
        assert_eq!(&caps[1], "nginx:1.27.0");
    }

    #[test]
    fn library_prefix_added_for_dockerhub_unqualified() {
        let kind = classify_image_ref("nginx:1.27.0");
        if let ImageRefKind::Tagged { image, tag } = kind {
            assert_eq!(image, "library/nginx");
            assert_eq!(tag, "1.27.0");
        } else {
            panic!("expected Tagged");
        }
    }

    #[test]
    fn library_prefix_not_added_for_registry_prefixed() {
        let kind = classify_image_ref("ghcr.io/foo/bar:v1");
        if let ImageRefKind::Tagged { image, tag } = kind {
            assert_eq!(image, "ghcr.io/foo/bar");
            assert_eq!(tag, "v1");
        } else {
            panic!("expected Tagged");
        }
    }

    // ── T007 m203 (#553) — HelmRenderError ──
    // (The render timeout's parsing and its tests are in
    // `catalog/context.rs` since spec 1697.)

    #[test]
    fn helm_render_error_display_formats_all_variants_m203() {
        let e = HelmRenderError::BinaryNotFound;
        assert_eq!(format!("{e}"), "`helm` binary not found on $PATH");

        let e = HelmRenderError::NonZeroExit {
            code: 42,
            stderr_head: "boom".into(),
        };
        assert_eq!(
            format!("{e}"),
            "`helm template` exited with code 42; stderr head: boom"
        );

        let e = HelmRenderError::Timeout { timeout_secs: 7 };
        assert_eq!(format!("{e}"), "`helm template` exceeded 7s timeout");

        // T016a (CG1): IoError variant unit test.
        let io_err = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "nope");
        let e = HelmRenderError::from(io_err);
        assert_eq!(format!("{e}"), "`helm template` I/O error: nope");
    }

    #[test]
    fn cap_stderr_lines_truncates_at_max_m203() {
        let bytes = b"line1\nline2\nline3\nline4\nline5";
        let capped = cap_stderr_lines(bytes, 3);
        assert_eq!(capped, "line1\nline2\nline3");
    }

    #[test]
    fn cap_stderr_lines_handles_shorter_input_m203() {
        let bytes = b"only";
        let capped = cap_stderr_lines(bytes, 20);
        assert_eq!(capped, "only");
    }

    #[test]
    fn m236_helm_design_tier_carries_unresolved_reason() {
        // Milestone 236 (C151): every helm-emitted component carries a
        // reason string; spec 1993 (FR-010): its kind's own.
        let purl = Purl::new("pkg:helm/example/waybill-fixture-chart@1.0.0").unwrap();
        let entry = build_helm_entry(
            purl,
            "waybill-fixture-chart".to_string(),
            "1.0.0".to_string(),
            "/tmp/Chart.yaml".to_string(),
            waybill_common::types::vocab::EvidenceKind::HelmChartYaml,
            BTreeMap::new(),
            REASON_CHART,
        );
        assert_eq!(entry.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design));
        let reason = entry
            .extra_annotations
            .get("waybill:unresolved-reason")
            .expect("C151 annotation present");
        assert_eq!(reason.as_str().unwrap(), REASON_CHART);
    }

    /// Spec 1993 (FR-010): each kind of entry gets its own reason, and only
    /// a dependency's names a chart dependency.
    #[test]
    fn s1993_each_kind_has_its_reason() {
        let reasons = [REASON_DEPENDENCY, REASON_CHART, REASON_IMAGE, REASON_IMAGE_RENDERED];
        let distinct: std::collections::BTreeSet<&str> = reasons.iter().copied().collect();
        assert_eq!(distinct.len(), reasons.len());
        assert!(REASON_DEPENDENCY.contains("Chart.yaml dependency"));
        for r in [REASON_CHART, REASON_IMAGE, REASON_IMAGE_RENDERED] {
            assert!(!r.contains("Chart.yaml dependency"), "{r}");
        }
    }
}
