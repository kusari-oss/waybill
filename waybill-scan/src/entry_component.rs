//! Converting a scanned entry into a component: its technique and
//! confidence, its supplier and its external references. Spec 2025: moved
//! from `scan_fs/mod.rs` (then in `waybill-cli`), which re-exports them,
//! because the binary tier's embedded-contents reader converts entries too.

use waybill_catalog::entry::PackageDbEntry;
use waybill_catalog::registry;
use waybill_common::resolution::ResolutionTechnique;

/// Confidence assigned to components read from an OS installed-package
/// database. Higher than `FILE_PATH_CONFIDENCE` because the db is
/// authoritative about what's installed (not a guess from a filename),
/// and lower than instrumentation (0.95) because we didn't observe the
/// install event itself.
pub const PACKAGE_DB_CONFIDENCE: f64 = 0.85;

/// Spec 1966 (#1999, FR-002): the confidence of a library identified by the
/// symbols a file defines (evidence kind `symbol-fingerprint`). Deliberate
/// and ordinal, as milestone 1366's 0.8: own-symbol evidence at a set's
/// `min_share` establishes that the library's code is present, below what a
/// version banner or a package record states.
pub const SYMBOL_EVIDENCE_CONFIDENCE: f64 = 0.8;

/// The technique of a component converted from a scanned entry.
pub fn entry_technique(entry: &PackageDbEntry) -> ResolutionTechnique {
    entry_evidence(entry).0
}

/// The technique and confidence of a component converted from a scanned
/// entry.
///
/// Spec 1964 (#2000): an entry named by its own file's hash (`?file-sha256=`,
/// the marker every pass uses for a file-level component, as in
/// `installed_lib/contain.rs` and `generate/bsi.rs`) is `HashMatch` at 1.0,
/// as the file tier's components are. That is checked first, because the
/// identity is the hash whatever else the entry carries. Otherwise the
/// binary evidence kind decides (spec 1646, spec 1648:
/// `binary::binary_kind_technique`), else `PackageDatabase`, at
/// `PACKAGE_DB_CONFIDENCE`.
pub fn entry_evidence(entry: &PackageDbEntry) -> (ResolutionTechnique, f64) {
    if entry.purl.as_str().contains("?file-sha256=") {
        return (ResolutionTechnique::HashMatch, 1.0);
    }
    let technique = entry
        .evidence_kind
        .and_then(crate::binary::binary_kind_technique)
        .unwrap_or(ResolutionTechnique::PackageDatabase);
    // Spec 1966 (FR-002): symbol evidence alone is below a banner's.
    if entry.evidence_kind == Some(waybill_common::types::vocab::EvidenceKind::SymbolFingerprint) {
        return (technique, SYMBOL_EVIDENCE_CONFIDENCE);
    }
    (technique, PACKAGE_DB_CONFIDENCE)
}

/// Spec 1646 census (research R6): `binary_derived_kind` for the other
/// binary-derived evidence, which keeps its technique here and is counted for
/// the follow-up issue (clarification 2).
pub fn census_entry_technique(entry: &PackageDbEntry) {
    if !tracing::enabled!(target: "waybill::version_census", tracing::Level::DEBUG) {
        return;
    }
    let kind = entry.evidence_kind;
    let now = entry_technique(entry);
    // Spec 1648 (research R3): `detected_go` is set on a Go binary's
    // file-level component and on a Go source-tree main module, not on the
    // components read from BuildInfo, so it is reported as what it is,
    // `detected-go`. BuildInfo is counted where `go_binary.rs` emits it.
    let other = match kind {
        Some(
            k @ (waybill_common::types::vocab::EvidenceKind::DynamicLinkage
            | waybill_common::types::vocab::EvidenceKind::EmbeddedSourcePath
            | waybill_common::types::vocab::EvidenceKind::CargoAuditable
            | waybill_common::types::vocab::EvidenceKind::ElfNotePackage),
        ) => Some(k.as_str()),
        _ if entry.detected_go == Some(true) => Some("detected-go"),
        // Intended default: the census counts only the kinds above and
        // Go's `detected-go`.
        _ => None,
    };
    if let Some(k) = other {
        let j = serde_json::json!({ "evidence_kind": k, "purl": entry.purl.as_str(), "technique": now.kebab_name() });
        tracing::debug!(target: "waybill::version_census", binary_derived_kind = %j);
    }
}

/// Derive a best-effort supplier string from a PURL when the
/// component's source didn't carry explicit maintainer metadata.
/// Drives CycloneDX `component.supplier.name` (sbomqs
/// `comp_with_supplier`) + SPDX 2.3 `Package.originator` + SPDX 3
/// `software:supplier`.
///
/// Precedence (highest first):
/// 1. Reader-populated `entry.maintainer` (FR-006) — applied at the
///    callsite via `entry.maintainer.clone().or_else(supplier_from_purl)`.
/// 2. Namespace-derived heuristic for ecosystems whose PURL namespace
///    carries informative supplier signal:
///    - `pkg:golang/<host>/<org>/<repo>` → `<host>/<org>`.
///    - `pkg:maven/<group>/<artifact>` → `<group>`.
///    - `pkg:npm/@<scope>/<name>` → `@<scope>`.
/// 3. **Milestone 132 US1 (FR-005)**: canonical PURL-ecosystem →
///    registry-name table fallback. Fills the Supplier Attribution gap
///    for ecosystems whose PURLs don't carry a discriminating namespace
///    (cargo, nuget, pypi, gem, apk, deb, rpm) and for unscoped npm.
///    Sets the emitted `supplier.name` field via the existing
///    `entry.maintainer.or_else` chain at `scan_fs/mod.rs:572`.
///
/// Spec 1971 (#2013): a cargo crate is given `crates.io` only when it is a
/// crates.io crate ([`waybill_cargo::cargo::from_crates_io`]); `source_type` is
/// the component's C1 value.
pub fn supplier_from_purl(purl: &waybill_common::types::purl::Purl, source_type: Option<&str>) -> Option<String> {
    let ecosystem = purl.ecosystem();
    // Spec 1978 (R5): no registry supplier for an artifact the reader records
    // as coming from elsewhere (spec 1971 did this for cargo).
    if !registry::may_claim_registry(purl, source_type) {
        return None;
    }
    if let Some(namespace) = namespace_supplier(purl) {
        return Some(namespace);
    }

    // Milestone 132 US1 (FR-005): canonical registry-name lookup table.
    const SUPPLIER_TABLE: &[(&str, &str)] = &[
        ("cargo", "crates.io"),
        ("nuget", "nuget.org"),
        ("maven", "Maven Central"),
        ("npm", "npmjs.com"),
        ("pypi", "PyPI"),
        ("gem", "RubyGems"),
        ("apk", "Alpine Package Maintainer"),
        ("deb", "Debian Package Maintainer"),
        ("rpm", "RPM Package Maintainer"),
    ];

    SUPPLIER_TABLE
        .iter()
        .find(|(eco, _)| *eco == ecosystem)
        .map(|(_, supplier)| (*supplier).to_string())
}

/// Existing namespace-derived heuristics (milestone 001) — preserved
/// because they emit MORE-specific supplier strings than the canonical
/// table can. Apply only when the PURL carries a namespace segment: a Go
/// module path's host and owner, a Maven group, an npm `@scope`.
fn namespace_supplier(purl: &waybill_common::types::purl::Purl) -> Option<String> {
    let namespace = purl.namespace()?;
    match purl.ecosystem() {
        "golang" => {
            let segments: Vec<&str> = namespace.split('/').collect();
            if segments.len() >= 2 {
                return Some(format!("{}/{}", segments[0], segments[1]));
            }
            Some(namespace.to_string())
        }
        "maven" => Some(namespace.to_string()),
        "npm" if namespace.starts_with('@') => Some(namespace.to_string()),
        _ => None,
    }
}

/// Spec 1989 (#2065, research R3): the supplier of the scanned project's own
/// package (a `main-module` entry): [`supplier_from_purl`] without its
/// registry table. The scanned tree is the project's own source, not a
/// registry's copy, as spec 1971 decided for cargo. A namespace supplier (a
/// Maven group, a Go host and owner, an npm `@scope`) names the project's own
/// organisation, so it is kept.
pub fn own_package_supplier(purl: &waybill_common::types::purl::Purl, source_type: Option<&str>) -> Option<String> {
    if !registry::may_claim_registry(purl, source_type) {
        return None;
    }
    namespace_supplier(purl)
}

/// Derive VCS / website external references from a PURL when the
/// module path embeds them. Currently limited to Go modules whose
/// canonical form starts with a known repo host — that's where the
/// signal is unambiguous.
///
/// Milestone 131 US3: extended to synthesize canonical registry
/// `website` URLs for `pkg:cargo`, `pkg:nuget`, and nested
/// `pkg:maven` components (FR-017..019), plus a `vcs` URL parsed
/// from cargo-auditable's `source` field when carried via the C98
/// `waybill:cargo-vcs-source-url` plumbing annotation (FR-020).
pub fn external_refs_from_purl(
    purl: &waybill_common::types::purl::Purl,
    source_type: Option<&str>,
    extra_annotations: &std::collections::BTreeMap<String, serde_json::Value>,
) -> Vec<waybill_common::resolution::ExternalReference> {
    use waybill_common::resolution::ExternalReference;
    let mut out = Vec::new();
    let ecosystem = purl.ecosystem();
    let name = purl.name();
    let version = purl.version().unwrap_or_default();
    // Spec 1971 (#2013): only a crates.io crate has a crates.io page or
    // download. A git, path, workspace or alternate-registry crate, or a
    // binary's crate not from `crates.io`, would get another package's, or
    // a dead link (64 of caliptra-sw's 66 workspace pages were 404s).
    let crates_io = waybill_cargo::cargo::from_crates_io(purl, source_type);
    // Spec 1978 (R5, #2037): a git, local, workspace or tarball npm dependency
    // has no npm registry tarball; deriving one names an artifact that is not
    // the dependency (or that does not exist).
    let npm_registry = registry::may_claim_registry(purl, source_type);
    match ecosystem {
        "golang" => {
            // Existing milestone-001 heuristic.
            if let Some(namespace) = purl.namespace() {
                let segments: Vec<&str> = namespace.split('/').collect();
                if segments.len() >= 2 {
                    let host = segments[0];
                    if matches!(host, "github.com" | "gitlab.com" | "bitbucket.org") {
                        let org = segments[1];
                        let repo = name;
                        out.push(ExternalReference {
                            ref_type: "vcs".to_string(),
                            url: format!("https://{host}/{org}/{repo}"),
                        });
                    }
                }
            }
        }
        "cargo" if crates_io && !name.is_empty() && !version.is_empty() => {
            // FR-017: crates.io registry website.
            out.push(ExternalReference {
                ref_type: "website".to_string(),
                url: format!("https://crates.io/crates/{name}/{version}"),
            });
        }
        "nuget" if !name.is_empty() && !version.is_empty() => {
            // FR-018: nuget.org registry website.
            out.push(ExternalReference {
                ref_type: "website".to_string(),
                url: format!("https://www.nuget.org/packages/{name}/{version}"),
            });
        }
        "maven" => {
            // FR-019: search.maven.org canonical per-artifact URL.
            // Gated on `waybill:source-mechanism = "maven-jar-nested"` so the
            // existing top-level milestone-009 reader's sidecar-derived URLs
            // aren't clobbered.
            let is_nested = waybill_common::types::vocab::source_mechanism(extra_annotations) == Some(waybill_common::types::vocab::SourceMechanism::MavenJarNested);
            if is_nested {
                if let Some(namespace) = purl.namespace() {
                    if !namespace.is_empty() && !name.is_empty() && !version.is_empty() {
                        out.push(ExternalReference {
                            ref_type: "website".to_string(),
                            url: format!(
                                "https://search.maven.org/artifact/{namespace}/{name}/{version}/jar"
                            ),
                        });
                    }
                }
            }
        }
        _ => {}
    }
    // ── Milestone 776 (FR-009 / FR-010): distribution URLs ──────────
    //
    // Emitted ONLY where the registry download URL is fully determined
    // by the PURL. Each scheme below was verified against a live
    // request during implementation (T026), not inferred from a
    // pattern that looked plausible.
    //
    // REJECTED — pypi, as a PURL DERIVATION.
    // `https://pypi.org/packages/source/{f}/{name}/{name}-{version}.tar.gz`
    // resolves for some packages and not others: the sdist filename
    // uses the PROJECT's own spelling, which the PURL does not carry
    // (PURL normalizes to hyphens, so `typing-extensions` 404s where
    // `typing_extensions` succeeds), and wheel-only projects publish no
    // sdist at all. Deriving it would fabricate dead URLs for a large
    // share of Python packages (FR-010, Principle IX).
    //
    // Still true, and still the reason there is no pypi arm in the
    // match below. #800 does not weaken it -- it removes the need for
    // it, for one reader: `uv.lock` RECORDS the artifact URL that the
    // resolve produced, so the pypi arm further down reads a measured
    // value instead of deriving one. Nothing is spelled, guessed or
    // normalized. Readers with no recorded URL still get nothing.
    //
    // DEFERRED — golang. `https://proxy.golang.org/{module}/@v/
    // {version}.zip` is valid, but the proxy requires `!x`
    // case-escaping for uppercase module paths, and Go modules
    // already receive a `vcs` reference above. Marginal gain against a
    // real transform risk; revisit if a consumer asks for it.
    // A placeholder version is semantically "no version" (FR-010) —
    // waybill stamps these when a reader could not resolve one. Left
    // unguarded they produce confidently-wrong URLs: the maven arm was
    // caught emitting `.../aopalliance/unknown/aopalliance-unknown.jar`,
    // a live 404, during T032's spot-check. A dead link is worse than
    // an absent one (Principle IX).
    //
    // #1119: shared with deps.dev enrichment, so the two cannot drift. A
    // private list here once missed `0.0.0-unknown`, the form twelve
    // readers synthesise.
    let version_is_placeholder = waybill_catalog::placeholder_version::is_placeholder_version(version);
    // A derived distribution URL asserts "this artifact is published at
    // this public registry path". Two cases make that assertion false
    // no matter how well-formed the URL is, and both were caught by
    // T032's live spot-check rather than by reasoning:
    //
    //  1. SNAPSHOT versions are never published to Maven Central — they
    //     live on separate snapshot repositories.
    //  2. The main module is the project BEING SCANNED, not a
    //     dependency fetched from a registry. `com.example/guice-demo`
    //     is not on Central and never will be.
    //
    // Both produced live 404s. Emitting them would be fabrication
    // (FR-010, Principle IX).
    let is_snapshot = version.to_ascii_uppercase().ends_with("-SNAPSHOT");
    // Same discriminator the website arm above uses; recomputed here
    // because that one is scoped to its match arm.
    let is_nested_jar = waybill_common::types::vocab::source_mechanism(extra_annotations) == Some(waybill_common::types::vocab::SourceMechanism::MavenJarNested);
    let is_main_module = extra_annotations
        .get("waybill:component-role")
        .and_then(|v| v.as_str())
        == Some("main-module");
    if !version_is_placeholder && !is_snapshot && !is_main_module {
        match ecosystem {
            // Verified: crates.io download endpoint (requires a
            // User-Agent when fetched, which is the consumer's
            // concern, not ours).
            "cargo" if crates_io && !name.is_empty() => {
                out.push(ExternalReference {
                    ref_type: "distribution".to_string(),
                    url: format!(
                        "https://crates.io/api/v1/crates/{name}/{version}/download"
                    ),
                });
            }
            // Verified for both plain and scoped names. The tarball
            // basename is the segment AFTER any `@scope/` prefix:
            // `@babel/code-frame` -> `code-frame-<version>.tgz`.
            "npm" if npm_registry && !name.is_empty() => {
                let full = match purl.namespace() {
                    Some(ns) if !ns.is_empty() => format!("{ns}/{name}"),
                    _ => name.to_string(),
                };
                out.push(ExternalReference {
                    ref_type: "distribution".to_string(),
                    url: format!(
                        "https://registry.npmjs.org/{full}/-/{name}-{version}.tgz"
                    ),
                });
            }
            // Verified: the v3 flat container. Both id and version
            // MUST be lowercased — a mixed-case path 404s, and the
            // deprecated v2 `nuget.org/api/v2/package/...` endpoint
            // 404s outright.
            "nuget" if !name.is_empty() => {
                let n = name.to_ascii_lowercase();
                let v = version.to_ascii_lowercase();
                out.push(ExternalReference {
                    ref_type: "distribution".to_string(),
                    url: format!(
                        "https://api.nuget.org/v3-flatcontainer/{n}/{v}/{n}.{v}.nupkg"
                    ),
                });
            }
            // #800: NOT derived. The URL is whatever `uv.lock` recorded
            // for the resolve, carried here by the uv reader on an
            // internal annotation and promoted to the native
            // `distribution` reference. The pypi rejection documented
            // above applies to derivation and does not apply here --
            // there is no spelling to guess, because the lockfile has
            // the filename.
            //
            // Scoped to the annotation's presence rather than to the
            // ecosystem: a pypi component from any other reader has no
            // recorded URL and correctly gets no reference. That also
            // makes this arm inert for the editable and virtual uv
            // shapes, which are the project being scanned rather than a
            // published artifact.
            "pypi" => {
                if let Some(url) = extra_annotations
                    .get(waybill_python::pip::uv_lock::ARTIFACT_URL_KEY)
                    .and_then(|v| v.as_str())
                {
                    if !url.is_empty() {
                        out.push(ExternalReference {
                            ref_type: "distribution".to_string(),
                            url: url.to_string(),
                        });
                    }
                }
            }
            // Verified: Maven Central layout, groupId dots -> slashes.
            //
            // Gated on the same `maven-jar-nested` discriminator the
            // website arm uses. A top-level JAR found on disk has
            // unknown provenance — we cannot establish it came from
            // Central, so claiming a Central URL for it is the same
            // unsupportable assertion that produced live 404s for
            // SNAPSHOT and main-module artifacts (FR-010).
            "maven" if !name.is_empty() && is_nested_jar => {
                if let Some(group) = purl.namespace() {
                    if !group.is_empty() {
                        let group_path = group.replace('.', "/");
                        out.push(ExternalReference {
                            ref_type: "distribution".to_string(),
                            url: format!(
                                "https://repo1.maven.org/maven2/{group_path}/{name}/{version}/{name}-{version}.jar"
                            ),
                        });
                    }
                }
            }
            _ => {}
        }
    }

    // Spec 1705 FR-007: the TheRock submodule(s) a component was built
    // from, as `git+<repository>@<commit>`.
    if let Some(list) = extra_annotations
        .get(crate::therock::join::SOURCE_VCS_KEY)
        .and_then(|v| v.as_array())
    {
        for url in list.iter().filter_map(|v| v.as_str()) {
            out.push(ExternalReference { ref_type: "vcs".to_string(), url: url.to_string() });
        }
    }
    // Spec 1971 (#2013): a git crate's location, as its package URL's
    // `vcs_url` names it (row A10's homes in every format).
    if ecosystem == "cargo" {
        if let Some(location) = purl.qualifier("vcs_url") {
            out.push(ExternalReference { ref_type: "vcs".to_string(), url: location });
        }
    }
    // FR-020: emit a `vcs`-type ExternalReference when cargo-auditable
    // carried a parseable `git+https://...` source field. The URL
    // itself flows through the C98 `waybill:cargo-vcs-source-url`
    // plumbing annotation, populated upstream at
    // `binary/entry.rs::cargo_auditable_packages_to_entries`.
    if let Some(vcs_url) = extra_annotations
        .get("waybill:cargo-vcs-source-url")
        .and_then(|v| v.as_str())
    {
        out.push(ExternalReference {
            ref_type: "vcs".to_string(),
            url: vcs_url.to_string(),
        });
    }
    // m776 FR-006 + FR-013: dedup + deterministic order over the
    // derived set before it leaves this function.
    waybill_common::resolution::normalize_external_references(&mut out);
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod supplier_tests {
    use super::supplier_from_purl;
    use waybill_common::types::purl::Purl;

    #[test]
    fn golang_host_and_org() {
        let p = Purl::new("pkg:golang/github.com/sirupsen/logrus@v1.9.3").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("github.com/sirupsen".to_string()));
    }

    #[test]
    fn maven_group_id() {
        let p = Purl::new("pkg:maven/com.fasterxml.jackson.core/jackson-core@2.17.2").unwrap();
        assert_eq!(
            supplier_from_purl(&p, None),
            Some("com.fasterxml.jackson.core".to_string()),
        );
    }

    #[test]
    fn npm_scoped_has_supplier() {
        let p = Purl::new("pkg:npm/%40types/node@20.1.0").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("@types".to_string()));
    }

    // Milestone 132 US1: FR-005 SUPPLIER_TABLE fallback flips these from
    // None to canonical registry names. Tests updated in-place rather than
    // duplicated so the assertions remain the source of truth for the
    // function's current behavior.

    #[test]
    fn npm_unscoped_resolves_via_table() {
        let p = Purl::new("pkg:npm/express@4.22.1").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("npmjs.com".to_string()));
    }

    #[test]
    fn cargo_resolves_via_table() {
        let p = Purl::new("pkg:cargo/serde@1.0.197").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("crates.io".to_string()));
    }

    #[test]
    fn nuget_resolves_via_table() {
        let p = Purl::new("pkg:nuget/Newtonsoft.Json@13.0.3").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("nuget.org".to_string()));
    }

    #[test]
    fn pypi_resolves_via_table() {
        let p = Purl::new("pkg:pypi/requests@2.31.0").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("PyPI".to_string()));
    }

    #[test]
    fn gem_resolves_via_table() {
        let p = Purl::new("pkg:gem/rails@7.1.2").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("RubyGems".to_string()));
    }

    /// Spec 1989 (#2065, research R3): a main module gets no registry
    /// supplier; its namespace supplier is kept.
    #[test]
    fn s1989_an_own_package_has_no_registry_supplier() {
        use waybill_common::types::purl::Purl;
        for p in ["pkg:npm/app@1.2.0", "pkg:pypi/app@1.2.0", "pkg:gem/app@1.2.0", "pkg:nuget/App@1.2.0", "pkg:cargo/app@1.2.0"] {
            let purl = Purl::new(p).unwrap();
            assert_eq!(crate::entry_component::own_package_supplier(&purl, None), None, "{p}");
            assert!(p.starts_with("pkg:cargo") || crate::entry_component::supplier_from_purl(&purl, None).is_some(), "{p}: a dependency keeps the table");
        }
        let cases = [
            ("pkg:maven/com.example/app@1.0", "com.example"),
            ("pkg:golang/github.com/acme/app@v1.0.0", "github.com/acme"),
            ("pkg:npm/%40acme/app@1.2.0", "@acme"),
        ];
        for (p, want) in cases {
            assert_eq!(crate::entry_component::own_package_supplier(&Purl::new(p).unwrap(), None).as_deref(), Some(want), "{p}");
        }
    }

    #[test]
    fn apk_resolves_via_table() {
        let p = Purl::new("pkg:apk/alpine/ca-certificates@20240226-r0").unwrap();
        // apk has a namespace (the distro) but it is not a golang/maven/npm
        // ecosystem; falls through to the SUPPLIER_TABLE.
        assert_eq!(
            supplier_from_purl(&p, None),
            Some("Alpine Package Maintainer".to_string()),
        );
    }

    #[test]
    fn deb_resolves_via_table() {
        let p = Purl::new("pkg:deb/debian/curl@7.74.0-1.3+deb11u14").unwrap();
        assert_eq!(
            supplier_from_purl(&p, None),
            Some("Debian Package Maintainer".to_string()),
        );
    }

    #[test]
    fn rpm_resolves_via_table() {
        let p = Purl::new("pkg:rpm/redhat/openssl@1.1.1k-12.el8_9").unwrap();
        assert_eq!(
            supplier_from_purl(&p, None),
            Some("RPM Package Maintainer".to_string()),
        );
    }

    #[test]
    fn bitbake_not_in_table_returns_none() {
        // FR-001 edge case: ecosystems not in the FR-005 table return None;
        // existing readers populate entry.maintainer instead.
        let p = Purl::new("pkg:bitbake/openssl@1.1.1w-r0").unwrap();
        assert_eq!(supplier_from_purl(&p, None), None);
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod external_refs_tests {
    use super::external_refs_from_purl;
    use waybill_common::types::purl::Purl;
    use std::collections::BTreeMap;

    fn no_annotations() -> BTreeMap<String, serde_json::Value> {
        BTreeMap::new()
    }

    /// m776: references are now additive — a component can carry both
    /// the registry landing page and a distribution URL. These helpers
    /// assert PRESENCE of the reference each test is really about,
    /// rather than an exact vector, so an additive change does not
    /// look like a regression (FR-011).
    fn find<'a>(
        refs: &'a [waybill_common::resolution::ExternalReference],
        ty: &str,
    ) -> Option<&'a waybill_common::resolution::ExternalReference> {
        refs.iter().find(|r| r.ref_type == ty)
    }

    /// Spec 1971 (#2013): a workspace, path or git crate gets no crates.io
    /// page or download, whatever its manifest's `publish` says (it replaces
    /// #1748's `publish` rule); a git crate gets its `vcs_url` as a `vcs`
    /// reference. Control: the crates.io crate of the same name keeps both.
    #[test]
    fn s1971_only_crates_io_crates_get_crates_io_references() {
        let bare = Purl::new("pkg:cargo/serde@1.0.197").unwrap();
        for st in ["workspace", "path", "git"] {
            let refs = external_refs_from_purl(&bare, Some(st), &no_annotations());
            assert!(find(&refs, "website").is_none() && find(&refs, "distribution").is_none(), "{st}: {refs:?}");
            assert_eq!(crate::entry_component::supplier_from_purl(&bare, Some(st)), None, "{st}");
        }
        let git = Purl::new("pkg:cargo/serde@1.0.197?vcs_url=git+https://example.invalid/serde.git%40abc").unwrap();
        let refs = external_refs_from_purl(&git, Some("git"), &no_annotations());
        assert_eq!(
            refs.iter().map(|r| (r.ref_type.as_str(), r.url.as_str())).collect::<Vec<_>>(),
            vec![("vcs", "git+https://example.invalid/serde.git@abc")]
        );
        let local = Purl::new("pkg:cargo/serde@1.0.197?source=local").unwrap();
        assert!(external_refs_from_purl(&local, None, &no_annotations()).is_empty());
        assert_eq!(crate::entry_component::supplier_from_purl(&local, None), None);
        let refs = external_refs_from_purl(&bare, None, &no_annotations());
        assert!(find(&refs, "website").is_some() && find(&refs, "distribution").is_some(), "control: {refs:?}");
        assert_eq!(crate::entry_component::supplier_from_purl(&bare, None).as_deref(), Some("crates.io"));
    }

    #[test]
    fn cargo_purl_emits_crates_io_website() {
        let p = Purl::new("pkg:cargo/serde@1.0.197").unwrap();
        let refs = external_refs_from_purl(&p, None, &no_annotations());
        let website = find(&refs, "website").expect("crates.io landing page must remain");
        assert_eq!(website.url, "https://crates.io/crates/serde/1.0.197");
        // m776 (FR-011): the distribution URL is ADDED alongside, not
        // swapped in. This test is about the landing page surviving.
        assert!(find(&refs, "distribution").is_some(), "m776 adds a distribution URL");
    }

    #[test]
    fn nuget_purl_emits_nuget_org_website() {
        let p = Purl::new("pkg:nuget/Microsoft.AspNetCore@8.0.27").unwrap();
        let refs = external_refs_from_purl(&p, None, &no_annotations());
        let website = find(&refs, "website").expect("nuget.org landing page must remain");
        assert_eq!(website.url, "https://www.nuget.org/packages/Microsoft.AspNetCore/8.0.27");
        assert!(find(&refs, "distribution").is_some(), "m776 adds a distribution URL");
    }

    #[test]
    fn maven_nested_emits_search_maven_website_when_gated() {
        let p = Purl::new("pkg:maven/com.example/foo@1.0.0").unwrap();
        let mut annotations = BTreeMap::new();
        waybill_common::types::vocab::set_source_mechanism(&mut annotations, waybill_common::types::vocab::SourceMechanism::MavenJarNested);
        let refs = external_refs_from_purl(&p, None, &annotations);
        let website = find(&refs, "website").expect("search.maven.org URL must remain");
        assert_eq!(
            website.url,
            "https://search.maven.org/artifact/com.example/foo/1.0.0/jar"
        );
        assert!(find(&refs, "distribution").is_some(), "m776 adds a distribution URL");
    }

    #[test]
    fn maven_top_level_does_not_emit_website() {
        // Top-level maven JARs (no source-mechanism annotation) get
        // their URLs from sidecar paths elsewhere; we don't synthesize
        // here to avoid clobbering.
        let p = Purl::new("pkg:maven/com.example/foo@1.0.0").unwrap();
        let refs = external_refs_from_purl(&p, None, &no_annotations());
        assert!(refs.is_empty());
    }

    #[test]
    fn cargo_with_vcs_annotation_emits_both_website_and_vcs() {
        let p = Purl::new("pkg:cargo/serde@1.0.197").unwrap();
        let mut annotations = BTreeMap::new();
        annotations.insert(
            "waybill:cargo-vcs-source-url".to_string(),
            serde_json::Value::String("https://github.com/serde-rs/serde".to_string()),
        );
        let refs = external_refs_from_purl(&p, None, &annotations);
        // m776: output is now sorted on (kind, url) for determinism
        // (FR-013), so positional assertions no longer hold. Assert on
        // content, which is what this test is actually about.
        assert!(find(&refs, "website").is_some());
        let vcs = find(&refs, "vcs").expect("cargo-auditable vcs URL must be emitted");
        assert_eq!(vcs.url, "https://github.com/serde-rs/serde");
        assert!(find(&refs, "distribution").is_some(), "m776 adds a distribution URL");
    }

    #[test]
    fn golang_heuristic_preserved() {
        let p = Purl::new("pkg:golang/github.com/sirupsen/logrus@v1.9.3").unwrap();
        let refs = external_refs_from_purl(&p, None, &no_annotations());
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].ref_type, "vcs");
        assert_eq!(refs[0].url, "https://github.com/sirupsen/logrus");
    }
}

// Spec 1964 (#2000): a file-level entry is identified by its own hash.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1964_entry_evidence_tests {
    use super::{entry_evidence, entry_technique, PackageDbEntry, PACKAGE_DB_CONFIDENCE, SYMBOL_EVIDENCE_CONFIDENCE};
    use waybill_common::resolution::ResolutionTechnique::{BinaryAnalysis, HashMatch, PackageDatabase};
    use waybill_common::types::purl::Purl;
    use waybill_common::types::vocab::EvidenceKind;

    const FILE: &str = "pkg:generic/libwaybill-fixture.so?file-sha256=\
        630a5c6c7fefc0f71f2b3d16a24d59a2c5e3dfde475f2ddcedae4bc67d79a682";

    fn entry(purl: &str, kind: Option<EvidenceKind>) -> PackageDbEntry {
        PackageDbEntry {
            purl: Purl::new(purl).unwrap(),
            name: "waybill-fixture".to_string(),
            version: String::new(),
            arch: None,
            source_path: String::new(),
            extra_source_paths: Vec::new(),
            depends: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            buildinfo_status: None,
            evidence_kind: kind,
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
        }
    }

    #[test]
    fn a_file_level_entry_is_hash_match_at_one() {
        assert_eq!(entry_evidence(&entry(FILE, None)), (HashMatch, 1.0));
    }

    #[test]
    fn the_file_hash_decides_before_the_evidence_kind() {
        let e = entry(FILE, Some(EvidenceKind::EmbeddedVersionString));
        assert_eq!(entry_evidence(&e), (HashMatch, 1.0));
    }

    #[test]
    fn other_entries_keep_their_technique_and_confidence() {
        let banner = entry("pkg:generic/waybill-fixture@1.0", Some(EvidenceKind::EmbeddedVersionString));
        assert_eq!(entry_evidence(&banner), (BinaryAnalysis, PACKAGE_DB_CONFIDENCE));
        let record = entry("pkg:cargo/waybill-fixture@1.0", None);
        assert_eq!(entry_evidence(&record), (PackageDatabase, PACKAGE_DB_CONFIDENCE));
        // A hash elsewhere in the package URL is not the file-level marker.
        let other = entry("pkg:generic/waybill-fixture@1.0?checksum=sha256:abc", None);
        assert_eq!(entry_evidence(&other), (PackageDatabase, PACKAGE_DB_CONFIDENCE));
    }

    /// Spec 1966 (FR-002): symbol evidence is `BinaryAnalysis` at 0.8; a
    /// banner stays at 0.85.
    #[test]
    fn s1966_symbol_evidence_is_at_its_own_confidence() {
        let symbols = entry("pkg:generic/waybill-fixture", Some(EvidenceKind::SymbolFingerprint));
        assert_eq!(entry_evidence(&symbols), (BinaryAnalysis, SYMBOL_EVIDENCE_CONFIDENCE));
        assert_eq!(SYMBOL_EVIDENCE_CONFIDENCE, 0.8);
        let banner = entry("pkg:generic/waybill-fixture@1.0", Some(EvidenceKind::EmbeddedVersionString));
        assert_eq!(entry_evidence(&banner), (BinaryAnalysis, PACKAGE_DB_CONFIDENCE));
    }

    #[test]
    fn the_census_reports_the_technique_the_component_gets() {
        for e in [
            entry(FILE, None),
            entry(FILE, Some(EvidenceKind::EmbeddedVersionString)),
            entry("pkg:generic/waybill-fixture@1.0", Some(EvidenceKind::EmbeddedVersionString)),
            entry("pkg:cargo/waybill-fixture@1.0", None),
        ] {
            assert_eq!(entry_technique(&e), entry_evidence(&e).0, "{}", e.purl.as_str());
        }
    }
}
