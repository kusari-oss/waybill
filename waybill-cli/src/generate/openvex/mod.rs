//! OpenVEX 0.2.0 JSON sidecar emitter (milestone 010).
//!
//! Emitted next to the SPDX file when a scan produces VEX statements.
//! Cross-referenced from the SPDX document via `externalDocumentRefs` with
//! `SHA256`. Not emitted when the scan produces no VEX statements (FR-016a).
//!
//! Statements come from evidence observed at scan time:
//! - graded nixpkgs backports (milestone 1035): one `fixed` per (component,
//!   CVE), on the component's build-qualified PURL (milestone 1436);
//! - nixpkgs' own security declarations (milestone 1050).
//!
//! [`vex_statements`] is the single source for this sidecar and for
//! CycloneDX `vulnerabilities[]` (milestone 1068). waybill does not match
//! components against advisory databases (`docs/architecture/enrichment.md`).
//! `ResolvedComponent.advisories` has no producer; it is read here only so a
//! future producer flows through both carriers unchanged.
//!
//! See [`statements`] for the typed model.

pub mod statements;
pub(crate) mod claims;

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::Context;
use data_encoding::BASE32_NOPAD;
use sha2::{Digest, Sha256};

use crate::generate::{EmittedArtifact, OutputConfig, ScanArtifacts};

use statements::{
    OpenVexDocument, OpenVexProduct, OpenVexStatement, OpenVexStatus,
    OpenVexVulnerability, OPENVEX_CONTEXT_V0_2_0,
};

/// The sidecar's filename when the SPDX document is at its default path,
/// and the name a serializer gives the sidecar artifact it returns. The CLI
/// writes it to [`sidecar_path_for`] of the SPDX output instead (#1443).
pub const OPENVEX_DEFAULT_FILENAME: &str = "waybill.openvex.json";

/// How an SPDX document names its sidecar: the SPDX 2.3
/// `externalDocumentRefs[]` id, and the SPDX 3 `externalRef` content type.
/// `sbom edit` finds the reference by these (#1454).
pub(crate) const SPDX23_DOCUMENT_REF: &str = "DocumentRef-OpenVEX";
pub(crate) const CONTENT_TYPE: &str = "application/openvex+json";

/// #1443 — where the sidecar for an SPDX document at `spdx_doc` goes: beside
/// it, named after it. `out/app.spdx.json` → `out/app.openvex.json`.
///
/// The document's name loses `.json` and then an `.spdx` or `.spdx3` marker,
/// so the default `waybill.spdx.json` still yields `waybill.openvex.json`.
/// Any other name keeps its stem whole: `scan1.json` → `scan1.openvex.json`.
pub(crate) fn sidecar_path_for(spdx_doc: &std::path::Path) -> PathBuf {
    let name = spdx_doc
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = name.strip_suffix(".json").unwrap_or(&name);
    let stem = stem
        .strip_suffix(".spdx3")
        .or_else(|| stem.strip_suffix(".spdx"))
        .filter(|s| !s.is_empty())
        .unwrap_or(stem);
    spdx_doc.with_file_name(format!("{stem}.openvex.json"))
}

/// Length of the base32 prefix used in the `@id` URI — same
/// 160-bit budget as SPDX's `documentNamespace` (32 chars × 5 bits).
const ID_HASH_PREFIX_LEN: usize = 32;
const ID_BASE: &str = "https://waybill.kusari.dev/openvex/";

/// The evidence grade every backport-derived statement carries (FR-012a).
///
/// Spelled into the impact statement rather than left to a separate field
/// because OpenVEX has no grade slot, and a consumer reading only the status
/// would otherwise see `fixed` with no indication of what it rests on
/// (milestone 1436 FR-004).
fn grade_note(cve: &str, grade: &str) -> String {
    format!(
        "Resolved by a nixpkgs backport applied to this build. \
         The patch-to-{cve} association is {grade}: it comes from the patch \
         filename, which is evidence the maintainers believed this version \
         vulnerable, but not proof the patch fully resolves the issue."
    )
}

/// What to do about a declaration-derived `affected` statement (#1443).
///
/// The subject is this build, and nixpkgs says the package in it is
/// vulnerable. waybill knows of no fix, so it names the two moves that
/// remove the declaration rather than inventing a fixed version. The
/// maintainer's text, carried in the impact statement, sometimes names one.
fn declaration_action(cve: &str) -> String {
    format!(
        "Remove this package from the build, or move to a nixpkgs revision \
         that no longer declares {cve} against it. The nixpkgs text in the \
         impact statement may name a specific fix; waybill has not checked \
         that one exists."
    )
}

/// The note a declaration-derived statement carries.
///
/// Says *who* asserted it, not only how strong it is. A consumer weighing
/// this against a patch-derived claim needs the source: "nixpkgs declares"
/// and "a filename contains" are different kinds of evidence, and the grade
/// alone does not convey which is which to a reader who has not memorised
/// the vocabulary.
///
/// Carries the maintainer's own words, because on the measured sample those
/// words routinely say more than the identifier does — the reason for the
/// declaration is often the actionable part.
fn declaration_note(cve: &str, grade: &str, text: &str) -> String {
    format!(
        "nixpkgs declares this package insecure. The {cve} association is \
         {grade}: it comes from `meta.knownVulnerabilities` in the package \
         set this build pins, which is a maintainer stating that this \
         version is vulnerable — stronger than a filename match, and still a \
         claim about the version rather than about whether this build \
         reaches the vulnerable code. nixpkgs says: {text}"
    )
}

/// Whether this statement is a backport claim a declaration displaces.
///
/// Milestone 1436 (research R10): the claim is a `fixed` on the component's
/// build-qualified PURL, and a declaration names the component. They are
/// compared on the PURL with its qualifiers removed, plus the CVE, so the
/// match does not depend on which passes added or kept the qualifier. Only
/// backport statements reach this; the declaration's own are unchanged
/// (FR-008).
fn is_withheld_backport(
    st: &OpenVexStatement,
    withheld: &std::collections::BTreeSet<(String, String)>,
) -> bool {
    use crate::scan_fs::package_db::nix::closure::emit::without_qualifiers;
    if st.status != OpenVexStatus::Fixed {
        return false;
    }
    st.products.first().is_some_and(|p| {
        withheld.iter().any(|(purl, cve)| {
            *cve == st.vulnerability.name
                && without_qualifiers(purl) == without_qualifiers(&p.id)
        })
    })
}

/// The build's own identity — the subject of every "this build" statement.
///
/// Since milestone 1436 only the declaration path names it: a backport claim
/// names the component's build-qualified PURL instead, because that is what
/// a scanner matches on.
///
/// #1436: the subject is the component the root selector elects, from the
/// same inputs every format emitter passes it, so the VEX and the document
/// cannot disagree about what "this build" is. A main-module lookup missed
/// the milestone-1377 rung: on a wrapper flake the evaluated Nix package is
/// the subject and there is no main module, so no statement was emitted.
///
/// When the selector elects no component (an operator override, a Maven
/// coordinate, a synthetic placeholder) there is no component PURL to name,
/// and the main module stands in as before: under an override every carrier
/// aliases it to the root. Failing that, under an override, the evaluated
/// package does, since it is what the override renames.
fn root_component_purl(artifacts: &ScanArtifacts<'_>) -> Option<String> {
    use crate::generate::root_selector::{evaluated_nix_package, select_root, ResolvedRootSubject};
    let purl_at = |i: usize| artifacts.components.get(i).map(|c| c.purl.as_str().to_string());
    let selection = select_root(
        artifacts.components,
        &artifacts.root_override,
        artifacts.scan_target_coord,
        artifacts.target_name,
        "0.0.0",
        artifacts.scan_target_kind,
    );
    if let ResolvedRootSubject::MainModule(i) = selection.subject {
        return purl_at(i);
    }
    artifacts
        .components
        .iter()
        .find(|c| {
            c.extra_annotations
                .get("waybill:component-role")
                .and_then(|v| v.as_str())
                == Some("main-module")
        })
        .map(|c| c.purl.as_str().to_string())
        .or_else(|| {
            evaluated_nix_package(artifacts.components, artifacts.scan_target_kind)
                .and_then(purl_at)
        })
}

/// Statements for what nixpkgs itself declares (spec US1).
///
/// One `affected` per (component, CVE), naming the **build** as product with
/// the declared component as a subcomponent. That is the same shape milestone
/// 1035 gives its `not_affected`, and deliberately so: under the FR-012
/// reconciliation a declaration displaces that statement, and a consumer
/// comparing what they got against what they would have got should be
/// comparing like with like.
///
/// The weaker, patch-derived `affected` stays version-scoped. The document
/// therefore carries two `affected` shapes, which is the point rather than an
/// inconsistency — the stronger evidence earns the stronger subject.
fn declaration_statements(
    artifacts: &ScanArtifacts<'_>,
    root: &str,
) -> Vec<OpenVexStatement> {
    use crate::scan_fs::package_db::nix::closure::patches::EvidenceGrade;
    let Some(summary) = artifacts.nixpkgs_security_summary else {
        return Vec::new();
    };
    let grade = EvidenceGrade::NixpkgsDeclared.wire();

    summary
        .findings
        .iter()
        .map(|f| OpenVexStatement {
            vulnerability: OpenVexVulnerability {
                name: f.vulnerability.clone(),
                description: None,
                aliases: Vec::new(),
            },
            products: vec![OpenVexProduct {
                id: root.to_string(),
                identifiers: [("purl".to_string(), root.to_string())]
                    .into_iter()
                    .collect(),
                subcomponents: vec![OpenVexProduct {
                    id: f.component_purl.clone(),
                    identifiers: [("purl".to_string(), f.component_purl.clone())]
                        .into_iter()
                        .collect(),
                    subcomponents: Vec::new(),
                }],
            }],
            status: OpenVexStatus::Affected,
            justification: None,
            impact_statement: Some(declaration_note(&f.vulnerability, grade, &f.text)),
            action_statement: Some(declaration_action(&f.vulnerability)),
        })
        .collect()
}

/// One `fixed` statement per (component, CVE) a backport resolves in every
/// build the component stands for (milestone 1436, FR-002).
///
/// The product is the component's own PURL, qualified with `nix_drv` so it
/// names this build and no other build of the same version (research R1,
/// R4). That is the shape scanners act on: grype matches a statement only
/// when its product is the scanned package's PURL, and never consults a
/// subcomponent (`specs/1436-vex-build-identity/measurements/`). So no root
/// is needed, and a document that names no subject still gets its claims.
///
/// This replaces milestone 1035's pair. Its `affected` half restated, as a
/// VEX statement, what `pedigree.patches[].resolves` already records about
/// the published version (FR-003); beside a `not_affected` on the same PURL
/// it was honoured by at most one of grype and Trivy, which break the tie in
/// opposite directions.
///
/// A CVE only some of the component's build variants resolve gets no
/// statement (research R4, Principle IX); C220 counts those.
fn backport_statements(artifacts: &ScanArtifacts<'_>) -> Vec<OpenVexStatement> {
    use crate::scan_fs::package_db::nix::closure::emit::{backport_claims, carries_build_identity};
    use crate::scan_fs::package_db::nix::closure::patches::EvidenceGrade;

    let grade = EvidenceGrade::FilenameDerived.wire();
    // Ordered by CVE, then PURL, so the sidecar is byte-stable.
    let mut pairs: std::collections::BTreeSet<(&str, &str)> = Default::default();
    for c in artifacts.components {
        if !carries_build_identity(c) {
            continue;
        }
        for cve in backport_claims(c) {
            pairs.insert((cve, c.purl.as_str()));
        }
    }
    pairs
        .into_iter()
        .map(|(cve, purl)| OpenVexStatement {
            vulnerability: OpenVexVulnerability {
                name: cve.to_string(),
                description: None,
                aliases: Vec::new(),
            },
            products: vec![OpenVexProduct {
                id: purl.to_string(),
                identifiers: [("purl".to_string(), purl.to_string())].into_iter().collect(),
                subcomponents: Vec::new(),
            }],
            status: OpenVexStatus::Fixed,
            justification: None,
            impact_statement: Some(grade_note(cve, grade)),
            action_statement: None,
        })
        .collect()
}

use crate::scan_fs::package_db::nix::declarations::ANN_NIXPKGS_DECLARATION;

/// Every VEX statement waybill makes about a scan, in emission order.
///
/// Milestone 1068 (#1039): the single source for both carriers — the OpenVEX
/// sidecar beside SPDX, and CycloneDX `vulnerabilities[]`. Built once per
/// document from that document's artifacts, so the two formats cannot
/// disagree about which statements exist.
pub(crate) fn vex_statements(artifacts: &ScanArtifacts<'_>) -> Vec<OpenVexStatement> {
    // Group advisories by id so one CVE that affects three
    // components emits one statement with three products[] — the
    // OpenVEX idiom, not three separate statements.
    //
    // Milestone 072 / T019: populate `OpenVexProduct.identifiers`
    // with the `purl` key (always — equal to the legacy `@id`
    // field). The `cyclonedx-bom-ref` and `spdx-spdxid` keys are
    // NOT populated here because at this emit-side construction
    // site we don't yet know which paired SBOM (CDX vs SPDX) the
    // sidecar will accompany — the per-format per-instance
    // identifier lookup happens at propagation time (T020) when
    // the target SBOM is known. Per `contracts/openvex-instance-
    // identifiers.md` C-1, `purl` alone is the documented baseline.
    let mut products_by_advisory: BTreeMap<String, Vec<OpenVexProduct>> =
        BTreeMap::new();
    for c in artifacts.components {
        for adv in &c.advisories {
            let purl = c.purl.as_str().to_string();
            let mut identifiers = std::collections::BTreeMap::new();
            identifiers.insert("purl".to_string(), purl.clone());
            products_by_advisory
                .entry(adv.id.clone())
                .or_default()
                .push(OpenVexProduct {
                    id: purl,
                    identifiers,
                    subcomponents: Vec::new(),
                });
        }
    }
    // Milestone 1035 (#1034, #1040): backport-derived statements, which are
    // the only ones waybill emits with a status stronger than
    // `under_investigation`.
    let backport = backport_statements(artifacts);
    // Milestone 1050: what nixpkgs itself declares, naming the build.
    let declared = match root_component_purl(artifacts) {
        Some(root) => declaration_statements(artifacts, &root),
        None => {
            // Every statement names the build as its product, so with no
            // subject component there is none to attach one to.
            // Say so: the scan summary reports the declarations it found,
            // and a document that then contains none of them looks like the
            // read failed. Measured on a bare Nix flake carrying no language
            // manifest -- five declarations found, nothing emitted, no word
            // about it.
            let found = artifacts
                .components
                .iter()
                .filter(|c| c.extra_annotations.contains_key(ANN_NIXPKGS_DECLARATION))
                .count();
            if found > 0 {
                tracing::warn!(
                    components_with_declarations = found,
                    "nixpkgs declarations found but not emitted as VEX: this scan has no \
                     subject component to name as the affected product. Supply \
                     --root-name/--root-version, or scan a tree with a language manifest."
                );
            }
            Vec::new()
        }
    };

    // FR-012. Where nixpkgs declares a CVE that a patch on the same component
    // also names, the declaration wins and the patch-derived `fixed` is
    // withheld (milestone 1436, research R10). A maintainer stating that a version is vulnerable outranks
    // a CVE read out of a filename, and emitting a `not_affected` against an
    // explicit contrary declaration would let a consumer dismiss a real
    // finding on the weaker evidence.
    //
    // Nothing is lost by withholding it: milestone 1035 records the patch in
    // the component's `pedigree.patches[]` regardless of what VEX says, so
    // the build's patching stays visible. What is suppressed is the
    // suppression, not the evidence (FR-013).
    //
    // Keyed on the declaration existing, not on its statement being emitted:
    // since milestone 1436 a backport claim needs no subject, so it is
    // emitted where a declaration (which still names the build) is not, and
    // withholding only beside an emitted declaration would let the claim
    // stand against nixpkgs' word.
    let backport = if artifacts.nixpkgs_security_summary.is_none() {
        backport
    } else {
        let withheld = artifacts
            .nixpkgs_security_summary
            .map(|s| {
                crate::scan_fs::package_db::nix::declarations::withheld_pairs(
                    artifacts.components,
                    &s.findings,
                )
            })
            .unwrap_or_default();
        backport
            .into_iter()
            .filter(|st| !is_withheld_backport(st, &withheld))
            .collect()
    };

    // One statement per advisory id, products[] deduped within, at
    // `under_investigation`: an advisory attached to a component says it
    // may apply, not that it does. Nothing attaches advisories today.
    let statements: Vec<OpenVexStatement> = products_by_advisory
        .into_iter()
        .map(|(id, mut products)| {
            products.sort_by(|a, b| a.id.cmp(&b.id));
            products.dedup_by(|a, b| a.id == b.id);
            OpenVexStatement {
                vulnerability: OpenVexVulnerability {
                    name: id,
                    description: None,
                    aliases: Vec::new(),
                },
                products,
                status: OpenVexStatus::UnderInvestigation,
                justification: None,
                impact_statement: None,
                action_statement: None,
            }
        })
        .collect();
    statements.into_iter().chain(backport).chain(declared).collect()
}

/// Build the OpenVEX sidecar for a scan. Returns `Ok(None)` when the scan
/// makes no VEX statement — no file is then written and the SPDX serializer
/// skips the `externalDocumentRefs` entry.
pub fn serialize_openvex(
    artifacts: &ScanArtifacts<'_>,
    cfg: &OutputConfig,
) -> anyhow::Result<Option<EmittedArtifact>> {
    let statements = vex_statements(artifacts);
    if statements.is_empty() {
        return Ok(None);
    }

    let author = format!("waybill-{}", cfg.mikebom_version);
    let timestamp = cfg
        .created
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let id = derive_openvex_id(artifacts, cfg.mikebom_version);

    let doc = OpenVexDocument {
        context: OPENVEX_CONTEXT_V0_2_0,
        id,
        author: author.clone(),
        timestamp,
        version: 1,
        tooling: Some(author),
        statements,
    };

    let bytes = serde_json::to_string_pretty(&doc)
        .context("serializing OpenVEX document")?
        .into_bytes();

    Ok(Some(EmittedArtifact {
        relative_path: PathBuf::from(OPENVEX_DEFAULT_FILENAME),
        bytes,
    }))
}

/// #1122 — how an SPDX document refers to its OpenVEX sidecar.
///
/// A relative reference in a document is resolved against the document's own
/// directory, so the reference is the sidecar's path relative to the SPDX
/// file. By default the sidecar is written beside the SPDX file and the
/// reference is its bare filename. With `--output openvex=<path>` the
/// reference is that path made relative to the SPDX file's directory.
///
/// `doc_formats` are the format ids whose `--output` override places this
/// SPDX document, tried in order (the deprecated SPDX 3 alias shares the
/// serializer); `doc_default` is where it lands without one.
pub(crate) fn sidecar_reference(
    overrides: &BTreeMap<String, PathBuf>,
    doc_formats: &[&str],
    doc_default: &str,
) -> String {
    let Some(sidecar) = overrides.get("openvex") else {
        return OPENVEX_DEFAULT_FILENAME.to_string();
    };
    let doc = doc_formats
        .iter()
        .find_map(|f| overrides.get(*f))
        .cloned()
        .unwrap_or_else(|| PathBuf::from(doc_default));
    let (Ok(sidecar_abs), Ok(doc_abs)) = (std::path::absolute(sidecar), std::path::absolute(&doc))
    else {
        return sidecar.to_string_lossy().into_owned();
    };
    let doc_dir = doc_abs.parent().unwrap_or(&doc_abs);
    relative_path(&sidecar_abs, doc_dir)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|| sidecar_abs.to_string_lossy().into_owned())
}

/// `target` relative to the directory `from`, both absolute. `None` when they
/// share no root (another Windows drive), where only an absolute path works.
fn relative_path(target: &std::path::Path, from: &std::path::Path) -> Option<PathBuf> {
    use std::path::Component;
    let t: Vec<Component<'_>> = target.components().collect();
    let f: Vec<Component<'_>> = from.components().collect();
    if t.first() != f.first() {
        return None;
    }
    let common = t.iter().zip(&f).take_while(|(a, b)| a == b).count();
    let mut out = PathBuf::new();
    for _ in common..f.len() {
        out.push("..");
    }
    for c in &t[common..] {
        out.push(c.as_os_str());
    }
    Some(out)
}

/// Derive a stable `@id` URI from the same inputs the SPDX
/// `documentNamespace` uses — target name + waybill version + sorted
/// component PURLs — plus a salt so the two IDs never collide.
fn derive_openvex_id(artifacts: &ScanArtifacts<'_>, mikebom_version: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"openvex-sidecar\n");
    hasher.update(b"target=");
    hasher.update(artifacts.target_name.as_bytes());
    hasher.update(b"\nmikebom=");
    hasher.update(mikebom_version.as_bytes());
    hasher.update(b"\npurls=");
    let mut purls: Vec<&str> =
        artifacts.components.iter().map(|c| c.purl.as_str()).collect();
    purls.sort_unstable();
    for p in purls {
        hasher.update(p.as_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    let encoded = BASE32_NOPAD.encode(&digest);
    format!("{ID_BASE}{}", &encoded[..ID_HASH_PREFIX_LEN])
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
pub(crate) mod tests {
    use super::*;
    use waybill_common::attestation::integrity::TraceIntegrity;
    use waybill_common::attestation::metadata::GenerationContext;
    use waybill_common::resolution::{
        AdvisoryRef, ResolutionEvidence, ResolutionTechnique, ResolvedComponent,
    };
    use waybill_common::types::purl::Purl;

    pub(crate) fn mk_component(purl: &str) -> ResolvedComponent {
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            purl: Purl::new(purl).unwrap(),
            name: "x".to_string(),
            version: "1".to_string(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::UrlPattern,
                confidence: 0.9,
                source_connection_ids: vec![],
                source_file_paths: vec![],
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: vec![],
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
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }

    pub(crate) fn empty_integrity() -> TraceIntegrity {
        TraceIntegrity {
            ring_buffer_overflows: 0,
            events_dropped: 0,
            uprobe_attach_failures: vec![],
            kprobe_attach_failures: vec![],
            partial_captures: vec![],
            bloom_filter_capacity: 0,
            bloom_filter_false_positive_rate: 0.0,
            filter_categories_applied: vec![],
            unresolved_relative_opens: 0,
            ..Default::default()
        }
    }

    pub(crate) fn mk_cfg() -> OutputConfig {
        OutputConfig {
            mikebom_version: "0.0.0-test",
            created: chrono::DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&chrono::Utc),
            overrides: std::collections::BTreeMap::new(),
        }
    }

    pub(crate) fn mk_artifacts<'a>(
        comps: &'a [ResolvedComponent],
        integ: &'a TraceIntegrity,
    ) -> ScanArtifacts<'a> {
        ScanArtifacts {
            document_facts: &crate::scan_fs::catalog::facts::NO_DOCUMENT_FACTS,
            target_name: "demo",
            nixpkgs_security_summary: None,
            components: comps,
            relationships: &[],
            integrity: integ,
            inventory_evidence: &[],
            os_release_missing_fields: &[],
            go_transitive_coverage: None,
            go_transitive_fallback_count: None,
            unresolved_declared_dep_count: 0,
            go_cache_warming: None,
            go_mod_why: None,
            go_workspace_mode: None,
            go_toolchains_detected: None,
            cross_ecosystem_edges_report: None,
            nix_closure_summary: None,
            helm_extraction_mode: None,
            pants_resolve_summary: None,
            resolve_identity: None,
            haskell_parse_summary: None,
            gradle_scan_summary: None,
            no_binary_scan_mode: None,
            image_source: None,
            scan_target_kind: Default::default(),
            scan_target_coord: None,
            generation_context: GenerationContext::FilesystemScan,
            include_dev: false,
            include_hashes: true,
            include_source_files: false,
            scan_roots: Vec::new(),
            // Milestone 221 US4 — test default preserves pre-m221 behavior.
            sbom_version: None,
            cyclonedx_version: crate::generate::cyclonedx::CycloneDxVersion::V1_6,
            profile: None,
            enrichment_degraded: None,
            scope_mode: crate::generate::ScopeMode::Artifact,
            source_document_binding: None,
            identifiers: &[],
            component_identifiers: &[],
            file_inventory_stats: None,
            nixpkgs_haskell_degraded: None,
            nix_eval_tier: None,
            nix_eval_degraded: None,
            nix_closure_degraded: None,
            git_submodule_coverage: None,
            binary_test_inputs_skipped: 0,
            installed_library_coverage: None,
            test_scope_coverage: None,
            bundled_source_trees: None,
            archives_not_opened: None,
            licence_coverage: None,
            cataloger_failures: &[],
            catalogers_selected: None,
            declared_downloads: None,
            cmake_fetch_coverage: None,
            cmake_build_tree_coverage: None,
            cmake_find_coverage: None,
            python_owned_binaries: None,
            closure_ecosystem_identity: None,
            cpe_coverage: None,
            closure_graph_admission: None,
            nix_evaluation_policy: None,
            ghc_boot_libraries: None,
            compiler_advisory_identity: None,
            nix_closure_contents: None,
            nix_closure_contents_unread: None,
            deps_dev_online: false,
            nix_eval_system: None,
            nixpkgs_haskell_resolution: None,
            nixpkgs_haskell_closure: None,
            scope_exemptions: None,
            file_inventory_mode: None,
            file_inventory_source_shapes: None,
            root_override: crate::generate::RootComponentOverride::default(),
            preserve_manifest_main_module: false,
            user_metadata: waybill::binding::user_metadata::UserMetadata::default(),
            sbom_type_override: None,
            spdx2_relationship_compat: crate::generate::Spdx2RelationshipCompat::Full,
            collisions_summary: None,
            compiler_pipeline: None,
            project_discovery_mode: None,
            project_discovery_dropped: None,
        }
    }

    /// #1122 — a split document names its namespaced sidecar, which split
    /// writes beside it; any of a document's format ids may place it.
    #[test]
    fn sidecar_reference_follows_split_naming_and_every_format_id() {
        let mut o = std::collections::BTreeMap::new();
        assert_eq!(sidecar_reference(&o, &["spdx-2.3-json"], "waybill.spdx.json"), OPENVEX_DEFAULT_FILENAME);
        o.insert("openvex".to_string(), PathBuf::from("app.waybill.openvex.json"));
        assert_eq!(
            sidecar_reference(&o, &["spdx-2.3-json"], "waybill.spdx.json"),
            "app.waybill.openvex.json",
        );
        o.insert("openvex".to_string(), PathBuf::from("out/vex.json"));
        o.insert("second-id".to_string(), PathBuf::from("out/doc.spdx3.json"));
        assert_eq!(
            sidecar_reference(&o, &["spdx-3-json", "second-id"], "waybill.spdx3.json"),
            "vex.json",
        );
    }

    #[test]
    fn empty_scan_returns_none() {
        let integ = empty_integrity();
        let comps = vec![mk_component("pkg:cargo/a@1")];
        let arts = mk_artifacts(&comps, &integ);
        let result = serialize_openvex(&arts, &mk_cfg()).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn scan_with_no_components_returns_none() {
        let integ = empty_integrity();
        let arts = mk_artifacts(&[], &integ);
        let result = serialize_openvex(&arts, &mk_cfg()).unwrap();
        assert!(result.is_none());
    }

    /// The store hash `backport_scan`'s component is qualified with.
    pub(crate) const UNZIP_DRV: &str = "0b1d6zkr6zq8m4rv7ah3ylnrwfkdsxfh";
    /// `pkg:generic/unzip@6.0` as milestone 1436 emits it.
    pub(crate) const UNZIP_Q: &str = "pkg:generic/unzip@6.0?nix_drv=0b1d6zkr6zq8m4rv7ah3ylnrwfkdsxfh";

    /// A closure component whose patches resolve `claims` in every build
    /// variant and `unscoped` in only some, qualified the way the closure
    /// tier qualifies it (through `qualify_backport_identities`, not by
    /// spelling the PURL out).
    pub(crate) fn backported(
        purl: &str,
        drv: &str,
        claims: &[&str],
        unscoped: &[&str],
    ) -> ResolvedComponent {
        use crate::scan_fs::package_db::nix::closure::emit::{
            qualify_backport_identities, ANN_BACKPORT_IDENTITY, ANN_CLOSURE_PATCHES,
        };
        let mut c = mk_component(purl);
        let resolves: Vec<serde_json::Value> = claims
            .iter()
            .chain(unscoped)
            .map(|id| serde_json::json!({"type": "security", "id": id}))
            .collect();
        c.extra_annotations.insert(
            ANN_CLOSURE_PATCHES.to_string(),
            serde_json::Value::String(
                serde_json::json!([{"type": "backport", "resolves": resolves}, {"type": "backport"}])
                    .to_string(),
            ),
        );
        c.extra_annotations.insert(
            ANN_BACKPORT_IDENTITY.to_string(),
            serde_json::json!({"nix_drv": drv, "claims": claims, "unscoped": unscoped}),
        );
        let mut one = [c];
        qualify_backport_identities(&mut one);
        let [c] = one;
        c
    }

    /// A closure-derived component applying one CVE-named patch, plus a main
    /// module (which a backport claim no longer names).
    pub(crate) fn backport_scan() -> Vec<ResolvedComponent> {
        let patched = backported("pkg:generic/unzip@6.0", UNZIP_DRV, &["CVE-2019-13232"], &[]);
        assert_eq!(patched.purl.as_str(), UNZIP_Q, "control: the fixture is qualified");
        let mut root = mk_component("pkg:generic/the-build@1.0");
        root.extra_annotations.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        vec![patched, root]
    }

    fn backport_statements_of(comps: &[ResolvedComponent]) -> Vec<serde_json::Value> {
        let integ = empty_integrity();
        let arts = mk_artifacts(comps, &integ);
        let artifact = serialize_openvex(&arts, &mk_cfg()).unwrap().unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&artifact.bytes).unwrap();
        doc["statements"].as_array().unwrap().clone()
    }

    // ============================================================
    // Milestone 1050 — what nixpkgs itself declares
    // ============================================================

    /// A build whose closure contains a package nixpkgs declares insecure.
    ///
    /// Built by hand rather than from a fixture, and deliberately: waybill
    /// resolves declarations against plain nixpkgs, so a fixture's own
    /// packages resolve to nothing and could not exercise this at all
    /// (research R8). The shapes below are what the spec constrains.
    pub(crate) fn declared_summary(
        findings: &[(&str, &str, &str)],
    ) -> crate::scan_fs::package_db::nix::declarations::NixpkgsSecuritySummary {
        use crate::scan_fs::package_db::nix::declarations::{
            DeclaredFinding, NixpkgsSecuritySummary,
        };
        NixpkgsSecuritySummary {
            members_checked: 1,
            findings: findings
                .iter()
                .map(|(purl, cve, text)| DeclaredFinding {
                    component_purl: (*purl).to_string(),
                    vulnerability: (*cve).to_string(),
                    text: (*text).to_string(),
                })
                .collect(),
            ..Default::default()
        }
    }

    fn scan_with_declarations(
        summary: &crate::scan_fs::package_db::nix::declarations::NixpkgsSecuritySummary,
    ) -> Vec<serde_json::Value> {
        let mut root = mk_component("pkg:generic/the-build@1.0");
        root.extra_annotations.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        let comps = [mk_component("pkg:generic/unzip@6.0"), root];
        let integ = empty_integrity();
        let mut arts = mk_artifacts(&comps, &integ);
        arts.nixpkgs_security_summary = Some(summary);
        let artifact = serialize_openvex(&arts, &mk_cfg()).unwrap().unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&artifact.bytes).unwrap();
        doc["statements"].as_array().unwrap().clone()
    }

    #[test]
    fn a_declaration_is_attributable_to_nixpkgs_and_distinct_from_a_patch() {
        // SC-002, both halves. Asserting only the contrast with
        // patch-derived would leave "attributable to nixpkgs" untested, and
        // a statement attributed to nothing would pass that.
        let s = declared_summary(&[(
            "pkg:generic/unzip@6.0",
            "CVE-2099-0001",
            "synthetic entry for the waybill fixture",
        )]);
        let stmts = scan_with_declarations(&s);
        // CONTROL: a statement was produced at all.
        assert_eq!(stmts.len(), 1, "{stmts:#?}");

        let note = stmts[0]["impact_statement"].as_str().unwrap_or_default();
        assert!(
            note.contains("nixpkgs declares"),
            "not positively attributed to nixpkgs: {note:?}"
        );
        assert!(
            note.contains("nixpkgs-declared"),
            "carries no grade: {note:?}"
        );
        assert!(
            !note.contains("filename-derived"),
            "must be distinguishable from a patch-derived claim: {note:?}"
        );
        assert!(
            note.contains("synthetic entry"),
            "the maintainer's own words are the actionable half: {note:?}"
        );
    }

    #[test]
    fn a_declaration_names_the_build_with_the_component_as_subcomponent() {
        // FR-006a. The same shape milestone 1035 gives its `not_affected`,
        // so the FR-012 swap compares like with like.
        let s = declared_summary(&[(
            "pkg:generic/unzip@6.0",
            "CVE-2099-0001",
            "synthetic",
        )]);
        let stmts = scan_with_declarations(&s);
        assert_eq!(stmts[0]["status"], "affected");
        assert_eq!(stmts[0]["products"][0]["@id"], "pkg:generic/the-build@1.0");
        assert_eq!(
            stmts[0]["products"][0]["subcomponents"][0]["@id"],
            "pkg:generic/unzip@6.0",
            "naming the component as the product would assert the version \
             itself is affected, which is a different and broader claim"
        );
    }

    #[test]
    fn a_declaration_naming_several_identifiers_yields_one_statement_each() {
        // FR-004. One statement per identifier, not one carrying a
        // concatenated subject a consumer would have to split.
        let s = declared_summary(&[
            ("pkg:generic/unzip@6.0", "CVE-2099-0001", "first"),
            ("pkg:generic/unzip@6.0", "CVE-2099-0002", "second"),
        ]);
        let stmts = scan_with_declarations(&s);
        assert_eq!(stmts.len(), 2);
        let names: std::collections::BTreeSet<&str> = stmts
            .iter()
            .filter_map(|s| s["vulnerability"]["name"].as_str())
            .collect();
        assert_eq!(
            names,
            ["CVE-2099-0001", "CVE-2099-0002"].into_iter().collect()
        );
    }

    #[test]
    fn a_scan_with_no_declarations_adds_no_statements() {
        // The common case: a build that permitted nothing. Must not read as
        // a failure, and must not fabricate a sidecar.
        let comps = [mk_component("pkg:generic/a@1")];
        let integ = empty_integrity();
        let arts = mk_artifacts(&comps, &integ);
        assert!(
            serialize_openvex(&arts, &mk_cfg()).unwrap().is_none(),
            "no advisories, no patches and no declarations means no sidecar"
        );
    }

    /// A component both patched and declared. Carries the milestone-1035
    /// patch annotation *and* appears in the declaration findings, which name
    /// it by its qualified PURL: the declaration pass looks components up
    /// after the closure tier has qualified them.
    pub(crate) fn contested_scan() -> (Vec<ResolvedComponent>, crate::scan_fs::package_db::nix::declarations::NixpkgsSecuritySummary) {
        let patched = backported("pkg:generic/unzip@6.0", UNZIP_DRV, &["CVE-2099-0001"], &[]);
        let mut root = mk_component("pkg:generic/the-build@1.0");
        root.extra_annotations.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        let summary = declared_summary(&[(
            UNZIP_Q,
            "CVE-2099-0001",
            "nixpkgs considers this version vulnerable",
        )]);
        (vec![patched, root], summary)
    }

    fn statements_with(
        comps: &[ResolvedComponent],
        summary: &crate::scan_fs::package_db::nix::declarations::NixpkgsSecuritySummary,
    ) -> Vec<serde_json::Value> {
        let integ = empty_integrity();
        let mut arts = mk_artifacts(comps, &integ);
        arts.nixpkgs_security_summary = Some(summary);
        let artifact = serialize_openvex(&arts, &mk_cfg()).unwrap().unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&artifact.bytes).unwrap();
        doc["statements"].as_array().unwrap().clone()
    }

    #[test]
    fn a_declaration_withholds_the_fixed_claim() {
        // Milestone 1436 research R10 (m1050 FR-012). Both halves asserted:
        // that the claim is gone, AND that the patch evidence survives.
        // Checking only the first would pass equally well if the pedigree
        // entry had been dropped too, which is the outcome this rule exists
        // to avoid.
        let (comps, summary) = contested_scan();
        // CONTROL: without the declaration the claim is made, so its absence
        // below is the withholding and not a claim never made.
        let free = statements_with(&comps, &declared_summary(&[]));
        assert!(free.iter().any(|s| s["status"] == "fixed"), "{free:#?}");
        let stmts = statements_with(&comps, &summary);
        let of = |st: &str| {
            stmts
                .iter()
                .filter(|s| s["status"] == st && s["vulnerability"]["name"] == "CVE-2099-0001")
                .count()
        };
        // CONTROL: statements were produced at all.
        assert!(!stmts.is_empty(), "{stmts:#?}");
        assert_eq!(
            of("fixed"),
            0,
            "the patch-derived claim must be withheld against an explicit \
             contrary declaration: {stmts:#?}"
        );
        assert!(of("affected") >= 1, "the declaration's affected must survive: {stmts:#?}");

        // The other half of FR-013: the patch evidence is untouched. VEX
        // withholds the claim; the pedigree still records the patch.
        let still_patched = comps.iter().any(|c| {
            c.extra_annotations
                .get(crate::scan_fs::package_db::nix::closure::emit::ANN_CLOSURE_PATCHES)
                .and_then(|v| v.as_str())
                .is_some_and(|s| s.contains("CVE-2099-0001"))
        });
        assert!(still_patched, "withholding the statement must not remove the patch evidence");
    }

    #[test]
    fn a_declaration_naming_the_unqualified_purl_withholds_the_claim_too() {
        // Research R10: matched on the PURL with qualifiers removed, so the
        // match does not depend on whether the finding was looked up before
        // or after the qualifier was applied.
        let (comps, _) = contested_scan();
        let free = statements_with(&comps, &declared_summary(&[]));
        assert!(free.iter().any(|s| s["status"] == "fixed"), "control: {free:#?}");
        let summary = declared_summary(&[("pkg:generic/unzip@6.0", "CVE-2099-0001", "insecure")]);
        let stmts = statements_with(&comps, &summary);
        // CONTROL: the declaration itself is emitted.
        assert!(stmts.iter().any(|s| s["status"] == "affected"), "control: {stmts:#?}");
        assert!(!stmts.iter().any(|s| s["status"] == "fixed"), "{stmts:#?}");
    }

    #[test]
    fn a_declaration_withholds_the_claim_even_with_no_subject_to_name() {
        // A backport claim needs no subject since milestone 1436; a
        // declaration still does. With no subject the declaration is not
        // emitted, and the claim it contradicts must not be emitted either.
        let (mut comps, summary) = contested_scan();
        comps.retain(|c| c.purl.as_str() != "pkg:generic/the-build@1.0");
        // CONTROL: with nothing declared, this subject-less scan does make the
        // claim, so the `None` below is the withholding.
        assert_eq!(backport_statements_of(&comps).len(), 1);
        let integ = empty_integrity();
        let mut arts = mk_artifacts(&comps, &integ);
        arts.nixpkgs_security_summary = Some(&summary);
        assert!(
            serialize_openvex(&arts, &mk_cfg()).unwrap().is_none(),
            "a fixed claim stood against nixpkgs' declaration"
        );
    }

    #[test]
    fn a_declaration_about_another_component_withholds_nothing() {
        // FR-014. Claims about different components are unrelated, and
        // neither displaces the other. Without this the rule would suppress
        // on CVE alone and silently drop a valid claim.
        let (comps, _) = contested_scan();
        let elsewhere = declared_summary(&[(
            "pkg:generic/something-else@1.0",
            "CVE-2099-0001",
            "different component",
        )]);
        let stmts = statements_with(&comps, &elsewhere);
        assert!(
            stmts.iter().any(|s| s["status"] == "fixed"),
            "a declaration about another component must not withhold this \
             one's claim: {stmts:#?}"
        );
    }

    #[test]
    fn a_backport_is_one_fixed_statement_on_the_qualified_component() {
        // Milestone 1436 FR-002. The product is the component's own
        // build-qualified PURL, with no subcomponent: grype matches a
        // statement only on its product, and never reads a subcomponent.
        let stmts = backport_statements_of(&backport_scan());
        // CONTROL: statements were produced at all.
        assert_eq!(stmts.len(), 1, "{stmts:#?}");
        let st = &stmts[0];
        assert_eq!(st["status"], "fixed");
        assert_eq!(st["vulnerability"]["name"], "CVE-2019-13232");
        assert_eq!(st["products"].as_array().map(Vec::len), Some(1));
        assert_eq!(st["products"][0]["@id"], UNZIP_Q);
        assert_eq!(st["products"][0]["identifiers"]["purl"], UNZIP_Q);
        assert!(st["products"][0]["subcomponents"].is_null(), "{st:#}");
        assert!(st["justification"].is_null() && st["action_statement"].is_null(), "{st:#}");
    }

    /// #1436 — a closure scan with no main module: the wrapper-flake shape.
    /// The evaluated package carries the milestone-1377 tag.
    fn wrapper_flake_scan() -> Vec<ResolvedComponent> {
        let mut comps = backport_scan();
        let evaluated = comps.iter_mut().find(|c| c.purl.as_str() == "pkg:generic/the-build@1.0").unwrap();
        evaluated.extra_annotations.remove("waybill:component-role");
        evaluated.extra_annotations.insert(
            crate::generate::root_selector::NIX_EVALUATED_PACKAGE_KEY.to_string(),
            serde_json::Value::Bool(true),
        );
        comps
    }

    fn closure_statements(
        comps: &[ResolvedComponent],
        root_override: crate::generate::RootComponentOverride,
    ) -> Vec<serde_json::Value> {
        let integ = empty_integrity();
        let mut arts = mk_artifacts(comps, &integ);
        arts.scan_target_kind = crate::generate::root_selector::ScanTargetKind::NixClosure;
        arts.root_override = root_override;
        let Some(artifact) = serialize_openvex(&arts, &mk_cfg()).unwrap() else {
            return Vec::new();
        };
        let doc: serde_json::Value = serde_json::from_slice(&artifact.bytes).unwrap();
        doc["statements"].as_array().unwrap().clone()
    }

    #[test]
    fn a_closure_with_no_main_module_still_gets_its_claim() {
        // #1436 part 1 was a claim lost for want of a subject. The claim now
        // names the component, so the subject no longer decides it.
        let stmts = closure_statements(&wrapper_flake_scan(), Default::default());
        assert_eq!(stmts.len(), 1, "{stmts:#?}");
        assert_eq!(stmts[0]["status"], "fixed");
        assert_eq!(stmts[0]["products"][0]["@id"], UNZIP_Q);
    }

    #[test]
    fn under_an_override_the_claim_still_names_the_component() {
        let over = crate::generate::RootComponentOverride {
            name: Some("waybill-fixture-override".to_string()),
            version: Some("9.9".to_string()),
            ..Default::default()
        };
        let stmts = closure_statements(&wrapper_flake_scan(), over);
        assert_eq!(
            stmts.iter().map(|s| s["products"][0]["@id"].clone()).collect::<Vec<_>>(),
            vec![serde_json::json!(UNZIP_Q)],
            "{stmts:#?}"
        );
    }

    #[test]
    fn statements_need_no_document_subject() {
        // No main module, no evaluated package, no override: nothing names
        // the build. Before milestone 1436 that meant no statement at all.
        let comps = vec![backported("pkg:generic/unzip@6.0", UNZIP_DRV, &["CVE-2019-13232"], &[])];
        let stmts = backport_statements_of(&comps);
        assert_eq!(stmts.len(), 1, "{stmts:#?}");
        assert_eq!(stmts[0]["products"][0]["@id"], UNZIP_Q);
    }

    #[test]
    fn the_fixed_statement_carries_its_grade() {
        // FR-004 (m1035 FR-012a). A claim resting on a filename must say so,
        // or a consumer suppresses a finding without knowing what the
        // suppression rests on.
        let stmts = backport_statements_of(&backport_scan());
        assert_eq!(stmts.len(), 1);
        let note = stmts[0]["impact_statement"].as_str().unwrap_or("");
        assert!(note.contains("filename-derived"), "no grade: {note:?}");
        assert!(note.contains("Resolved by a nixpkgs backport"), "{note:?}");
    }

    #[test]
    fn a_backport_emits_no_affected_statement() {
        // FR-003. The version-level claim lives in
        // `pedigree.patches[].resolves`. As a VEX `affected` beside the
        // claim, grype and Trivy each honour a different one of the two.
        let stmts = backport_statements_of(&backport_scan());
        // CONTROL: the backport did produce a statement.
        assert!(!stmts.is_empty());
        for st in &stmts {
            assert_eq!(st["status"], "fixed", "{st:#}");
        }
        // And no statement names the component unqualified, which would
        // cover every build of unzip 6.0.
        assert!(
            !stmts.iter().any(|s| s["products"][0]["@id"] == "pkg:generic/unzip@6.0"
                || s["products"][0]["subcomponents"][0]["@id"] == "pkg:generic/unzip@6.0"),
            "{stmts:#?}"
        );
    }

    #[test]
    fn each_backport_claim_is_exactly_one_statement() {
        // FR-002: one statement per (component, CVE). Two components share
        // one CVE and one carries a second, so a per-CVE grouping (m1035's,
        // one statement with two products) and a pair per claim are both
        // detectable.
        let comps = vec![
            backported("pkg:generic/unzip@6.0", UNZIP_DRV, &["CVE-2099-0001", "CVE-2099-0002"], &[]),
            backported(
                "pkg:generic/libssh2@1.11.1",
                "3x56w4b43g8b5ysjx4qdq15madfs7jxb",
                &["CVE-2099-0001"],
                &[],
            ),
        ];
        let stmts = backport_statements_of(&comps);
        let mut seen: Vec<(String, String)> = stmts
            .iter()
            .flat_map(|s| {
                s["products"].as_array().unwrap().iter().map(move |p| {
                    (
                        p["@id"].as_str().unwrap().to_string(),
                        s["vulnerability"]["name"].as_str().unwrap().to_string(),
                    )
                })
            })
            .collect();
        assert_eq!(stmts.len(), 3, "{stmts:#?}");
        seen.sort();
        assert_eq!(
            seen,
            vec![
                ("pkg:generic/libssh2@1.11.1?nix_drv=3x56w4b43g8b5ysjx4qdq15madfs7jxb".to_string(), "CVE-2099-0001".to_string()),
                (UNZIP_Q.to_string(), "CVE-2099-0001".to_string()),
                (UNZIP_Q.to_string(), "CVE-2099-0002".to_string()),
            ]
        );
    }

    #[test]
    fn a_cve_not_every_variant_resolves_gets_no_statement() {
        // Research R4: the component stands for builds that lack the patch.
        let comps = vec![backported(
            "pkg:generic/unzip@6.0",
            "0b1d6zkr6zq8m4rv7ah3ylnrwfkdsxfh,9s0k1rfm4y0gn1p6dq8jrx5fhkw2lc3v",
            &["CVE-2099-0001"],
            &["CVE-2099-0004"],
        )];
        let stmts = backport_statements_of(&comps);
        let names: Vec<&str> = stmts.iter().filter_map(|s| s["vulnerability"]["name"].as_str()).collect();
        assert_eq!(names, ["CVE-2099-0001"], "{stmts:#?}");
    }

    #[test]
    fn a_component_whose_purl_lost_its_qualifier_gets_no_claim() {
        // A claim on the unqualified PURL would cover every build of the
        // version (SC-002's leak). The identity is recorded but the PURL does
        // not carry it, so nothing is claimed.
        let mut c = backported("pkg:generic/unzip@6.0", UNZIP_DRV, &["CVE-2099-0001"], &[]);
        c.purl = waybill_common::types::purl::Purl::new("pkg:generic/unzip@6.0").unwrap();
        let integ = empty_integrity();
        let comps = [c];
        let arts = mk_artifacts(&comps, &integ);
        assert!(serialize_openvex(&arts, &mk_cfg()).unwrap().is_none());
    }

    #[test]
    fn a_patch_naming_no_cve_produces_no_statement_either_way() {
        // Nothing to assert about: there is no vulnerability identifier, so
        // an `affected` would name nothing and a `not_affected` would
        // suppress nothing.
        let mut c = mk_component("pkg:generic/quiet@1.0");
        c.extra_annotations.insert(
            crate::scan_fs::package_db::nix::closure::emit::ANN_CLOSURE_PATCHES
                .to_string(),
            serde_json::Value::String(r#"[{"type":"backport"}]"#.to_string()),
        );
        let mut root = mk_component("pkg:generic/the-build@1.0");
        root.extra_annotations.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        let integ = empty_integrity();
        let comps = [c, root];
        let arts = mk_artifacts(&comps, &integ);
        assert!(
            serialize_openvex(&arts, &mk_cfg()).unwrap().is_none(),
            "no advisories and no CVE-named patch means no sidecar"
        );
    }

    #[test]
    fn one_advisory_produces_one_statement() {
        let mut c = mk_component("pkg:cargo/a@1");
        c.advisories = vec![AdvisoryRef {
            id: "CVE-2024-1234".to_string(),
            source: "osv".to_string(),
            url: None,
        }];
        let integ = empty_integrity();
        let comps = [c];
        let arts = mk_artifacts(&comps, &integ);
        let artifact = serialize_openvex(&arts, &mk_cfg()).unwrap().unwrap();
        assert_eq!(
            artifact.relative_path,
            std::path::PathBuf::from(OPENVEX_DEFAULT_FILENAME)
        );
        let doc: serde_json::Value = serde_json::from_slice(&artifact.bytes).unwrap();
        assert_eq!(doc["@context"], OPENVEX_CONTEXT_V0_2_0);
        assert!(doc["@id"].as_str().unwrap().starts_with(ID_BASE));
        assert_eq!(doc["version"], 1);
        assert_eq!(doc["author"], "waybill-0.0.0-test");
        let stmts = doc["statements"].as_array().unwrap();
        assert_eq!(stmts.len(), 1);
        assert_eq!(stmts[0]["vulnerability"]["name"], "CVE-2024-1234");
        assert_eq!(stmts[0]["status"], "under_investigation");
        assert_eq!(stmts[0]["products"][0]["@id"], "pkg:cargo/a@1");
    }

    #[test]
    fn same_cve_across_two_components_emits_one_statement_with_two_products() {
        let mut c1 = mk_component("pkg:cargo/a@1");
        let mut c2 = mk_component("pkg:cargo/b@2");
        let adv = AdvisoryRef {
            id: "CVE-2024-5555".to_string(),
            source: "osv".to_string(),
            url: None,
        };
        c1.advisories = vec![adv.clone()];
        c2.advisories = vec![adv];
        let integ = empty_integrity();
        let comps = [c1, c2];
        let arts = mk_artifacts(&comps, &integ);
        let artifact = serialize_openvex(&arts, &mk_cfg()).unwrap().unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&artifact.bytes).unwrap();
        let stmts = doc["statements"].as_array().unwrap();
        assert_eq!(stmts.len(), 1, "one statement per CVE");
        let products = stmts[0]["products"].as_array().unwrap();
        assert_eq!(products.len(), 2);
        // Products are sorted alphabetically so re-runs are byte-stable.
        assert_eq!(products[0]["@id"], "pkg:cargo/a@1");
        assert_eq!(products[1]["@id"], "pkg:cargo/b@2");
    }

    #[test]
    fn two_cves_emit_two_statements_sorted_by_id() {
        let mut c = mk_component("pkg:cargo/a@1");
        c.advisories = vec![
            AdvisoryRef {
                id: "CVE-2024-0002".to_string(),
                source: "osv".to_string(),
                url: None,
            },
            AdvisoryRef {
                id: "CVE-2024-0001".to_string(),
                source: "osv".to_string(),
                url: None,
            },
        ];
        let integ = empty_integrity();
        let comps = [c];
        let arts = mk_artifacts(&comps, &integ);
        let artifact = serialize_openvex(&arts, &mk_cfg()).unwrap().unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&artifact.bytes).unwrap();
        let stmts = doc["statements"].as_array().unwrap();
        assert_eq!(stmts.len(), 2);
        // BTreeMap iteration is sorted, so CVE-0001 comes first.
        assert_eq!(stmts[0]["vulnerability"]["name"], "CVE-2024-0001");
        assert_eq!(stmts[1]["vulnerability"]["name"], "CVE-2024-0002");
    }

    #[test]
    fn id_is_deterministic_for_identical_inputs() {
        let mut c = mk_component("pkg:cargo/a@1");
        c.advisories = vec![AdvisoryRef {
            id: "CVE-X".to_string(),
            source: "osv".to_string(),
            url: None,
        }];
        let integ = empty_integrity();
        let comps = [c];
        let arts = mk_artifacts(&comps, &integ);
        let a = serialize_openvex(&arts, &mk_cfg()).unwrap().unwrap();
        let b = serialize_openvex(&arts, &mk_cfg()).unwrap().unwrap();
        let a_doc: serde_json::Value = serde_json::from_slice(&a.bytes).unwrap();
        let b_doc: serde_json::Value = serde_json::from_slice(&b.bytes).unwrap();
        assert_eq!(a_doc["@id"], b_doc["@id"]);
    }

    // ============================================================
    // #1443 — OpenVEX 0.2.0 requires `action_statement` on `affected`
    // ============================================================

    fn openvex_schema_errors(doc: &serde_json::Value) -> Vec<String> {
        let raw = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/schemas/openvex-0.2.0.json"),
        )
        .unwrap();
        let schema: serde_json::Value = serde_json::from_str(&raw).unwrap();
        jsonschema::validator_for(&schema)
            .unwrap()
            .iter_errors(doc)
            .map(|e| format!("{e} at {}", e.instance_path()))
            .collect()
    }

    /// The three sidecars the two sources can produce: backports alone,
    /// declarations alone, and both on one component.
    fn every_sidecar_shape() -> Vec<(&'static str, serde_json::Value)> {
        let integ = empty_integrity();
        let doc = |arts: &ScanArtifacts<'_>| -> serde_json::Value {
            serde_json::from_slice(&serialize_openvex(arts, &mk_cfg()).unwrap().unwrap().bytes)
                .unwrap()
        };
        let backport = backport_scan();
        let declared = declared_summary(&[("pkg:generic/unzip@6.0", "CVE-2099-0001", "synthetic")]);
        let mut root = mk_component("pkg:generic/the-build@1.0");
        root.extra_annotations.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        let declared_comps = [mk_component("pkg:generic/unzip@6.0"), root];
        let (contested, contested_summary) = contested_scan();

        let mut declared_arts = mk_artifacts(&declared_comps, &integ);
        declared_arts.nixpkgs_security_summary = Some(&declared);
        let mut contested_arts = mk_artifacts(&contested, &integ);
        contested_arts.nixpkgs_security_summary = Some(&contested_summary);
        vec![
            ("backport", doc(&mk_artifacts(&backport, &integ))),
            ("declaration", doc(&declared_arts)),
            ("contested", doc(&contested_arts)),
        ]
    }

    #[test]
    fn every_sidecar_shape_validates_against_the_openvex_schema() {
        for (label, doc) in every_sidecar_shape() {
            // CONTROL: the shape holds a statement at all, and each shape
            // holds the status its source emits: `fixed` for a backport,
            // `affected` for a declaration.
            let statuses: Vec<&str> = doc["statements"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|s| s["status"].as_str())
                .collect();
            let expected = if label == "backport" { "fixed" } else { "affected" };
            assert!(statuses.contains(&expected), "{label}: no {expected} statement: {doc:#}");
            let errors = openvex_schema_errors(&doc);
            assert!(errors.is_empty(), "{label}: {} schema errors:\n{}", errors.len(), errors.join("\n"));
        }
    }

    #[test]
    fn each_affected_statement_says_what_to_do_within_its_evidence() {
        for (label, doc) in every_sidecar_shape() {
            for st in doc["statements"].as_array().unwrap() {
                let cve = st["vulnerability"]["name"].as_str().unwrap();
                let action = st["action_statement"].as_str();
                if st["status"] != "affected" {
                    assert!(action.is_none(), "{label}: action on {}: {st:#}", st["status"]);
                    continue;
                }
                let action = action.unwrap_or_else(|| panic!("{label}: no action: {st:#}"));
                assert!(action.contains(cve), "{label}: {action:?}");
                let lower = action.to_lowercase();
                assert!(
                    !lower.contains("resolved") && !lower.contains("fixed in"),
                    "{label}: the action claims a resolution its evidence does not show: {action:?}"
                );
                // Milestone 1436: only a declaration says `affected`, and it
                // rests on nixpkgs, so it must say so. A backport never says
                // `affected` (FR-003), so no statement here may be one.
                assert!(
                    !st["products"][0]["subcomponents"].is_null(),
                    "{label}: an affected statement that is not a declaration: {st:#}"
                );
                assert!(action.contains("nixpkgs"), "{label}: {action:?}");
            }
        }
    }
}
