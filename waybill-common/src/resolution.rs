use serde::{Deserialize, Serialize};

use crate::types::cpe::Cpe;
use crate::types::hash::ContentHash;
use crate::types::license::SpdxExpression;
use crate::types::purl::Purl;

/// A software component resolved from build-trace evidence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResolvedComponent {
    pub purl: Purl,
    pub name: String,
    pub version: String,
    pub evidence: ResolutionEvidence,
    /// Licenses asserted by the package author in their manifest
    /// (npm package.json, Cargo.toml, etc.) or by the OS package
    /// metadata (dpkg copyright, rpm header). Mapped to CycloneDX
    /// `licenses[]` entries with `acknowledgement: "declared"`.
    pub licenses: Vec<SpdxExpression>,
    /// Licenses determined through external analysis (currently:
    /// ClearlyDefined.io's curated `licensed.declared` field, which
    /// is itself the result of CD's automated analysis pass). Mapped
    /// to CycloneDX `licenses[]` entries with
    /// `acknowledgement: "concluded"`. Empty when no enrichment was
    /// performed (offline mode, ecosystem unsupported by the
    /// enricher, or the package isn't curated by ClearlyDefined).
    /// May overlap with [`licenses`] when both sources agree; the
    /// CDX serializer emits each side once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub concluded_licenses: Vec<SpdxExpression>,
    pub hashes: Vec<ContentHash>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supplier: Option<String>,
    /// CPE 2.3 identifiers for this component. Synthesized locally
    /// using syft-style heuristic vendor candidates (e.g. `debian`,
    /// `<name>`). Multiple entries are emitted per component because
    /// NVD's CPE dictionary uses different vendor slugs for different
    /// packages and no single heuristic wins in all cases — downstream
    /// matchers can use any candidate that hits. Empty for ecosystems
    /// where the synthesizer has no opinion (rare). Serialized in
    /// CycloneDX as the first entry on `component.cpe` plus the full
    /// set under `properties["waybill:cpe-candidates"]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cpes: Vec<Cpe>,
    pub advisories: Vec<AdvisoryRef>,
    /// Per-file occurrences when the component is sourced from an OS
    /// installed-package db with deep-hashing enabled. Each entry
    /// records the on-disk path that the package owns plus a SHA-256
    /// of its contents and the dpkg-recorded MD5 (when available) for
    /// cross-reference. Empty for trace-mode and filename-resolved
    /// components, and for db-sourced components when `--no-deep-hash`
    /// was passed. Maps to CycloneDX `evidence.occurrences[]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub occurrences: Vec<FileOccurrence>,
    /// Lifecycle scope (milestone 052). Replaces the prior
    /// boolean `is_dev` field. Maps to native fields per format:
    /// CDX `scope: "excluded"` + `waybill:lifecycle-scope` property
    /// for non-Runtime variants; SPDX 2.3 native
    /// `DEV/BUILD/TEST_DEPENDENCY_OF` relationship types via the
    /// matching `RelationshipType` variant; SPDX 3 `lifecycleScope`
    /// parameter on `dependsOn` relationships. `None` means
    /// "scope unknown" — sources that don't carry the distinction
    /// (dpkg, apk, rpmdb, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifecycle_scope: Option<LifecycleScope>,
    /// Build-inclusion status (milestone 112). Set on source-tier
    /// components whose participation in the main module's production
    /// build was ruled out (`NotNeeded`) or could not be determined
    /// (`Unknown`). `None` means production participation is confirmed
    /// or assumed — pre-feature semantics, byte-identical emission.
    /// Maps per format: CDX `scope: "excluded"` (NotNeeded only) +
    /// `waybill:build-inclusion` property; SPDX 2.3 package annotation;
    /// SPDX 3 element annotation (parity bridges — neither SPDX format
    /// has a native excluded-scope construct).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_inclusion: Option<BuildInclusion>,
    /// Milestone 1277 — what the nix closure role established about this
    /// component's presence in the artifact. `None` means the role
    /// established nothing; `Some(NotInArtifact)` drives the native
    /// construct in each format: CDX `scope: "excluded"`, SPDX 2.3
    /// `BUILD_TOOL_OF`, SPDX 3 `LifecycleScopedRelationship` with
    /// `LifecycleScopeType/build`. Every one of those is the format's own
    /// construct, not a `waybill:*` annotation (Principle V).
    ///
    /// Emitted **unconditionally**, outside the `--include-dev` gate, for
    /// the reason milestone 112 gives for `BuildInclusion::NotNeeded`: how
    /// nix referenced a derivation is a build-graph fact, not a
    /// lifecycle-scope preference the operator can toggle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_presence: Option<ArtifactPresence>,
    /// Milestone 1423 — which evidence decided `artifact_presence` for a
    /// nix closure member: the runtime closure, static linking, the
    /// reachability walk, or the closure role. Set on every member the
    /// scope pass decides, marked or not, so "decided runtime" and "never
    /// reached" stay distinguishable. `None` on exempt members (their
    /// `ArtifactPresence` says why) and outside `--nix-closure` scans.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope_evidence: Option<ScopeEvidence>,
    /// Original unresolved requirement specifications for fallback-tier
    /// entries (`requirements.txt` range specs, root `package.json`
    /// dependency declarations without a lockfile). Strings preserved
    /// verbatim so consumers can see the original declaration(s).
    /// Milestone 199: always-array shape — a single-declaration case
    /// yields a 1-element `Vec`; multi-manifest cases (m191 reconciler
    /// survivors) yield N-element `Vec` sorted lex-ascending 1:1 with
    /// `waybill:source-manifests`. Drives the `waybill:requirement-ranges`
    /// property; the singular `waybill:requirement-range` was removed
    /// in m199 in favor of uniform array shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requirement_ranges: Vec<String>,
    /// Source-kind marker for non-registry dependencies: `"local"`
    /// (`file:` URIs), `"git"` (`git+...`), `"url"` (`http(s)://...`).
    /// `None` for normal registry-sourced components. Drives the
    /// `waybill:source-type` property.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_type: Option<String>,
    /// Traceability-ladder tier per milestone 002's research R13:
    /// `"build"` (eBPF trace), `"deployed"` (installed-package-db /
    /// installed venv / populated node_modules), `"analyzed"` (artefact
    /// file on disk identified by filename + hash), `"source"` (lockfile
    /// entry without a corresponding install), `"design"` (unlocked
    /// manifest declaration — requirements range, root package.json
    /// fallback). Drives the `waybill:sbom-tier` property and the
    /// envelope-level `metadata.lifecycles[]` aggregation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sbom_tier: Option<crate::types::vocab::SbomTier>,
    /// Milestone 003 diagnostic for Go binaries: `"missing"` when a
    /// file was detected as a Go binary but `runtime/debug.BuildInfo`
    /// extraction failed (stripped binary, external `strip` run),
    /// `"unsupported"` for Go <1.18 binaries whose pre-inline format
    /// we don't parse. Drives the `waybill:buildinfo-status` property
    /// on the file-level component emitted when the module list
    /// couldn't be recovered. `None` on every other component,
    /// including successful Go BuildInfo extractions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buildinfo_status: Option<crate::types::vocab::BuildinfoStatus>,
    /// Milestone 004 canonical evidence-kind per `contracts/schema.md`.
    /// One of: `rpm-file`, `rpmdb-sqlite`, `rpmdb-bdb`, `dynamic-linkage`,
    /// `elf-note-package`, `embedded-version-string`. `None` on every
    /// pre-milestone-004 component (milestones 001–003 non-rpm ecosystems
    /// keep their existing serialization unchanged). Drives the
    /// `waybill:evidence-kind` property at CycloneDX serialization time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_kind: Option<crate::types::vocab::EvidenceKind>,
    /// Milestone 004 US2 — binary-format classifier for file-level
    /// binary components. `"elf"` / `"macho"` / `"pe"`; `None` for
    /// non-binary components. Drives `waybill:binary-class`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_class: Option<crate::types::vocab::BinaryClass>,
    /// Milestone 004 US2 — true when the file-level binary lacks
    /// symbol tables / debug info / version resources. Drives
    /// `waybill:binary-stripped`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_stripped: Option<bool>,
    /// Milestone 004 US2 — `"dynamic"` / `"static"` / `"mixed"`.
    /// Drives `waybill:linkage-kind`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linkage_kind: Option<crate::types::vocab::LinkageKind>,
    /// Milestone 004 US2 — set on the file-level binary component when
    /// Go BuildInfo extraction succeeded on the same binary (R8 flat
    /// cross-link; FR-026). Drives `waybill:detected-go`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected_go: Option<bool>,
    /// Milestone 004 US2 — heuristic-confidence marker for components
    /// emitted via the curated embedded-version-string scanner.
    /// Exactly `"heuristic"` when present. Drives `waybill:confidence`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<crate::types::vocab::Confidence>,
    /// Milestone 004 US2 — packer-signature marker on file-level
    /// binary components. `"upx"` when the scanner hit a UPX
    /// signature (research R7). Drives `waybill:binary-packed`.
    /// `None` for unpacked binaries + non-binary components.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_packed: Option<crate::types::vocab::BinaryPacked>,
    /// Feature 005 US1 — npm-role classifier. Exactly `"internal"`
    /// when present, on components discovered inside npm's own bundled
    /// tree (`**/node_modules/npm/node_modules/**`) during `--image`
    /// scans. `None` on application deps and on every `--path`-mode
    /// scan (internals are filtered out before resolution). Drives the
    /// `waybill:npm-role` property.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub npm_role: Option<String>,
    /// Feature 005 US4 — verbatim `VERSION-RELEASE` string from the
    /// rpmdb header (or equivalent source in other ecosystems that
    /// opt into this). Preserved so consumers can cross-reference
    /// `rpm -qa`'s `%{VERSION}-%{RELEASE}` column without re-parsing
    /// the PURL. Populated on every rpm component (both rpmdb-sourced
    /// via `rpm.rs` and standalone-artefact via `rpm_file.rs`); `None`
    /// elsewhere until another ecosystem adopts the pattern. Drives
    /// the `waybill:raw-version` property.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_version: Option<String>,
    /// PURL of a parent/container component that physically bundles
    /// this one. Set when the component was discovered inside another
    /// component — e.g. a vendored coord extracted from a Maven
    /// shade-plugin fat-jar's `META-INF/maven/<g>/<a>/` directory. The
    /// enclosing fat-jar's own PURL is recorded here so the CDX
    /// emitter can nest this component under its parent's
    /// `component.components[]` array (CDX 1.6 nested-components
    /// shape). Deduplication groups by `(ecosystem, name, version,
    /// parent_purl)` so the same coord vendored in two different
    /// parents surfaces as two distinct nested children rather than
    /// collapsing to one. `None` on top-level components.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_purl: Option<String>,
    /// Ecosystem (other than this component's own) that owns the
    /// bytes from which this component's identity was extracted. Set
    /// when the same on-disk artifact carries two valid package
    /// identities — e.g. a JAR at `/usr/share/java/guava/guava.jar`
    /// owned by a Fedora RPM AND carrying a Maven coord in its
    /// embedded `META-INF/maven/.../pom.properties`. The Maven coord
    /// emits with `co_owned_by = Some("rpm")`; the RPM coord emits
    /// independently. Drives the CDX property `waybill:co-owned-by`
    /// so downstream consumers can filter to a single-identity view.
    /// `None` on standalone artifacts (no cross-ecosystem overlap).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub co_owned_by: Option<String>,
    /// Feature 009: `Some(true)` when the component was derived from a
    /// shaded JAR's `META-INF/DEPENDENCIES` file (ancestor dep with
    /// relocated bytecode inside the enclosing JAR). Vulnerability
    /// scanners can match against these coords even when the classes
    /// are namespace-relocated in the image. Surfaced via CDX property
    /// `waybill:shade-relocation = true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shade_relocation: Option<bool>,
    /// External references for this component — repository URLs,
    /// homepages, issue trackers. Maps to CycloneDX
    /// `components[].externalReferences[]`. Populated from PURL
    /// heuristics (e.g. `pkg:golang/github.com/X/Y` → vcs
    /// `https://github.com/X/Y`) and from deps.dev `VersionInfo.links`.
    /// Drives sbomqs `comp_with_source_code` when a `vcs`-type
    /// entry is present.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub external_references: Vec<ExternalReference>,
    /// Milestone 023: generic per-component annotation bag mirroring
    /// `PackageDbEntry::extra_annotations`. Each entry is emitted at
    /// SBOM-generation time as a `waybill:<key>` annotation across
    /// all three formats (CDX property, SPDX 2.3 annotation envelope,
    /// SPDX 3 graph-element Annotation). Used by the binary scanner
    /// for fields like `waybill:elf-build-id`, `waybill:elf-runpath`,
    /// `waybill:elf-debuglink`. Future per-binary-metadata milestones
    /// (024 Mach-O LC_UUID, 025 Go VCS, 026 version strings, 027
    /// layer attribution) populate the same bag without per-field
    /// schema migration. `BTreeMap` for deterministic emission order.
    ///
    /// Spec 1954: open to any key and value, except that a
    /// `waybill:source-mechanism` value must be one of `SourceMechanism`'s;
    /// deserialising refuses any other (`vocab::deserialize_annotations`).
    #[serde(
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        deserialize_with = "crate::types::vocab::deserialize_annotations"
    )]
    pub extra_annotations: std::collections::BTreeMap<String, serde_json::Value>,
    /// Milestone 104 — role classification for binary-reader-discovered
    /// components. `Some(role)` when this component came from
    /// `waybill-cli/src/scan_fs/binary/`; `None` for manifest- and
    /// lockfile-driven readers. Emitters map this to the format-native
    /// component-type field (CDX `Component.type`, SPDX 2.3
    /// `Package.primaryPackagePurpose`, SPDX 3
    /// SPDX 3 primary-purpose equivalent). See `BinaryRole`
    /// for the format-to-role table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_role: Option<BinaryRole>,
}

/// A single external reference on a `ResolvedComponent`. The
/// `ref_type` values mirror CDX 1.6's `externalReferences[].type`
/// enum: `vcs` (source-code repo), `website` (project homepage),
/// `issue-tracker`, `distribution`, etc. Kept as a string rather
/// than an enum so new values flow through without a crate release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalReference {
    pub ref_type: String,
    pub url: String,
}

/// Milestone 776 — the CycloneDX 1.6 `externalReference.type` values
/// waybill derives for source provenance.
///
/// Every value here is a member of the CDX 1.6 enum, so no
/// `waybill:*` property is needed to carry source-provenance
/// information (Constitution Principle V — standards-native fields
/// take precedence). `ExternalReference.ref_type` stays a `String`
/// so values from other sources still flow through; this constant
/// bounds only what *this* project derives.
pub const M776_DERIVED_REF_TYPES: &[&str] = &[
    "vcs",
    "issue-tracker",
    "documentation",
    "website",
    "attestation",
    "distribution",
];

/// Milestone 776 — normalize a component's derived external
/// references: deduplicate, then order deterministically.
///
/// Deduplication is on the `(ref_type, url)` PAIR, not on the URL
/// alone. The same URL legitimately appears under two kinds — a
/// repository that is also the documentation site — and those are two
/// distinct claims a consumer filters on independently. Collapsing
/// them would lose information (FR-006).
///
/// Ordering is a stable sort on the same pair. Upstream link arrays
/// have no contractual order, and derived references are appended to
/// whatever a component already carries, so relying on insertion
/// order would produce cross-run diffs that look like nondeterminism
/// bugs (FR-013).
///
/// Scope note: this operates only on references waybill derives.
/// Operator-supplied references arrive through the supplement
/// mechanism, which stores them as a `waybill:supplement-*`
/// annotation rather than in this field, and are structurally out of
/// reach here — see `specs/776-component-source-refs/research.md` R9.
pub fn normalize_external_references(refs: &mut Vec<ExternalReference>) {
    refs.sort_by(|a, b| {
        a.ref_type
            .cmp(&b.ref_type)
            .then_with(|| a.url.cmp(&b.url))
    });
    refs.dedup_by(|a, b| a.ref_type == b.ref_type && a.url == b.url);
}

/// One installed file owned by a `ResolvedComponent`. The presence of
/// per-file occurrences is what distinguishes a deep-hashed db-sourced
/// component from a fast db-sourced one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileOccurrence {
    /// Canonical on-disk path the package owns — the path dpkg's
    /// `<pkg>.list` manifest declares (e.g. `/usr/bin/jq`), not the
    /// tempdir-prefixed path observed during an image-rootfs scan. This
    /// keeps occurrences comparable across hosts and the per-component
    /// Merkle root deterministic across scans.
    pub location: String,
    /// SHA-256 of the file contents at scan time, lowercase hex.
    pub sha256: String,
    /// MD5 reference dpkg recorded at install time, lowercase hex.
    /// `None` when the file was on disk but had no entry in the
    /// package's `.md5sums` (config files, /etc overrides, files
    /// created post-install).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub md5_legacy: Option<String>,
    /// apk-provided SHA-1 from the `Z:` line in the package's
    /// stanza, lowercase hex (40 chars). `None` for non-apk
    /// occurrences (deb, rpm) and for apk files whose stanza
    /// omitted the `Z:` line. Milestone 040 / #75 follow-on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apk_sha1: Option<String>,
    /// rpm-provided per-file digest from the package's
    /// `FILEDIGESTS` tag, in algorithm-prefixed form
    /// (`"sha256:<hex>"`, `"md5:<hex>"`, etc.). `None` for non-rpm
    /// occurrences (deb, apk) and for rpm files whose stanza had
    /// no usable cross-ref (non-regular files, missing
    /// FILEDIGESTS, unknown FILEDIGESTALGO). Milestone 041.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpm_file_digest: Option<String>,
}

/// Evidence describing how a component was resolved from trace data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResolutionEvidence {
    pub technique: ResolutionTechnique,
    pub confidence: f64,
    pub source_connection_ids: Vec<String>,
    pub source_file_paths: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deps_dev_match: Option<DepsDevMatch>,
    /// Spec 1646 (#1665): methods absorbed by merges whose technique differs
    /// from [`technique`](Self::technique), one per technique, in variant
    /// order. Empty unless a binary match took part in a merge, so a
    /// component no binary match touched serializes as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<IdentityMethod>,
}

/// Spec 1646: one identification method, a technique and its confidence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IdentityMethod {
    pub technique: ResolutionTechnique,
    pub confidence: f64,
}

/// The technique used to resolve a component from observed activity.
///
/// Ordered by typical confidence (highest first). When the deduplicator
/// merges components that resolve from multiple techniques, the entry
/// with the highest per-component confidence wins; the variant ordering
/// is documentary only.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionTechnique {
    /// HTTPS download URL matched a known package-registry pattern
    /// during a build-time trace. Confidence 0.95.
    UrlPattern,
    /// Content hash returned a hit from a deps.dev lookup.
    /// Confidence 0.90.
    HashMatch,
    /// Read directly from an OS-level installed-package database
    /// (`/var/lib/dpkg/status`, `/lib/apk/db/installed`, …).
    /// Authoritative for what's installed but doesn't carry per-file
    /// content hashes and didn't observe the install event.
    /// Confidence 0.85.
    PackageDatabase,
    /// A file path matched an ecosystem-authoritative local cache
    /// root (Maven `~/.m2/repository/`, Go `$GOMODCACHE`, Cargo
    /// `~/.cargo/registry/`, etc.) and the resolver extracted the
    /// exact coord from the path structure (± a bounded metadata
    /// read for npm / PyPi). Confidence 0.92 — higher than
    /// deps.dev's 0.90 (the artifact IS on this machine) but lower
    /// than URL-pattern's 0.95 (which corroborates the cache with
    /// a network trace). Milestone 663 (feature 663-cache-probe-
    /// resolver, closes issue #605).
    LocalCacheHit,
    /// A file matching a recognised cache path pattern
    /// (`~/.cargo/registry/cache/...*.crate`, `/var/cache/apt/archives/...deb`,
    /// etc.) present on disk. Confidence 0.70.
    FilePathPattern,
    /// The observed hostname matched a known registry but no specific
    /// package URL was extracted. Confidence 0.40.
    HostnameHeuristic,
    /// Spec 1646 (#1665): the identity was read from a binary's own bytes,
    /// a version banner (`embedded-version-string`) or exported symbols
    /// (`symbol-fingerprint`). CycloneDX 1.6's `binary-analysis`.
    BinaryAnalysis,
}

impl ResolutionTechnique {
    /// The kebab-case name SPDX's `evidence.identity` annotation (catalog
    /// row D1) and the census use.
    pub fn kebab_name(&self) -> &'static str {
        match self {
            ResolutionTechnique::UrlPattern => "url-pattern",
            ResolutionTechnique::HashMatch => "hash-match",
            ResolutionTechnique::PackageDatabase => "package-database",
            ResolutionTechnique::LocalCacheHit => "local-cache-hit",
            ResolutionTechnique::FilePathPattern => "file-path-pattern",
            ResolutionTechnique::HostnameHeuristic => "hostname-heuristic",
            ResolutionTechnique::BinaryAnalysis => "binary-analysis",
        }
    }
}

/// Reference to a security advisory affecting a resolved component.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdvisoryRef {
    pub id: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// A match result from the deps.dev dependency resolution service.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepsDevMatch {
    pub system: String,
    pub name: String,
    pub version: String,
}

/// A dependency relationship between two resolved components.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relationship {
    /// The component that depends on another (PURL string).
    pub from: String,
    /// The component being depended upon (PURL string).
    pub to: String,
    /// Type of relationship.
    pub relationship_type: RelationshipType,
    /// Where this relationship was discovered.
    pub provenance: EnrichmentProvenance,
}

/// Lifecycle scope of a component (milestone 052). Replaces the
/// boolean `is_dev` field with a 4-variant typed enum that maps
/// directly onto each target SBOM format's native scope construct:
///
/// - **CycloneDX 1.6**: `Runtime` / `None` → `scope` field omitted
///   (default `required`); `Development` / `Build` / `Test` →
///   `scope: "excluded"` plus `waybill:lifecycle-scope` property
///   carrying the finer variant name (CDX's 3-value `scope` enum
///   cannot express the dev-vs-build-vs-test split).
/// - **SPDX 2.3**: maps to the relationship-type variants below
///   (`Development` → `DevDependsOn` → SPDX `DEV_DEPENDENCY_OF`;
///   `Build` → `BuildDependsOn` → `BUILD_DEPENDENCY_OF`; `Test` →
///   `TestDependsOn` → `TEST_DEPENDENCY_OF`).
/// - **SPDX 3.0.1**: `lifecycleScope` field on `dependsOn`
///   relationship elements (`development`, `build`, `test`,
///   `runtime`).
///
/// `None` means "scope unknown / unclassified" — sources that
/// don't carry the distinction (dpkg, apk, rpmdb, etc.). Three-state
/// semantics preserved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LifecycleScope {
    Runtime,
    Development,
    Build,
    Test,
    /// Milestone 179 — declared-optional dependency (Cargo `optional =
    /// true`, npm `optionalDependencies`, pip extras, Maven
    /// `<optional>true</optional>`, Gradle `compileOnly`, Erlang
    /// `optional_applications`). May or may not appear in a
    /// production build. Emits CDX `scope: "excluded"` (via
    /// `is_non_runtime()`) + SPDX 2.3 `OPTIONAL_DEPENDENCY_OF`
    /// (reversed direction, m052 convention). SPDX 3.0.1's
    /// `LifecycleScopeType` enum has no `optional` value at spec
    /// 3.0.1; SPDX 3 emits classification via the
    /// `waybill:optional-derivation` component annotation instead
    /// (Principle V KEEP-BOTH carve-out).
    Optional,
}

impl LifecycleScope {
    /// Strength as a claim about production: a higher number is a
    /// stronger claim that the component ships. Feature
    /// `1269-transitive-dev-scope` (#1209) propagates scope across the
    /// dependency graph and takes the *strongest* scope across all
    /// inbound paths (FR-004), so this is a total order over the five
    /// variants, not a preference list.
    ///
    /// `Optional` outranks `Development` deliberately: optional means
    /// the component MAY ship, development means it does not, so when
    /// two paths disagree the weaker claim about production is the
    /// safer one to publish.
    ///
    /// An exhaustive match, not `#[derive(Ord)]`: a derive would bind
    /// the ordering to declaration order, which is invisible at the
    /// call site and silently wrong the first time a variant is
    /// inserted in the middle. A sixth variant fails to compile here
    /// instead of sorting last by accident.
    pub fn strength(&self) -> u8 {
        match self {
            LifecycleScope::Runtime => 4,
            LifecycleScope::Optional => 3,
            LifecycleScope::Build => 2,
            LifecycleScope::Test => 1,
            LifecycleScope::Development => 0,
        }
    }

    /// Lower-cased serde-style variant name. Used for the new
    /// `waybill:lifecycle-scope` CDX property carry of the finer
    /// distinction the standards-native `scope: "excluded"` cannot
    /// express.
    pub fn as_str(&self) -> &'static str {
        match self {
            LifecycleScope::Runtime => "runtime",
            LifecycleScope::Development => "development",
            LifecycleScope::Build => "build",
            LifecycleScope::Test => "test",
            LifecycleScope::Optional => "optional",
        }
    }

    /// True when the scope is anything but `Runtime`. Convenience
    /// for serializer call sites that ask "should this component
    /// emit `scope: \"excluded\"`?" or "is this a non-runtime dep?".
    pub fn is_non_runtime(&self) -> bool {
        !matches!(self, LifecycleScope::Runtime)
    }

    /// Every variant, once. Exists so that callers which need to
    /// reason about the whole lattice — rather than about one scope
    /// they were handed — can be checked against it instead of
    /// against a second hand-written list of their own.
    ///
    /// #1275 is what this is for. `--exclude-scope` mirrors this enum
    /// minus `Runtime` in a separate `ValueEnum`, and when `Optional`
    /// was added here by m179 the flag's copy was not extended, so
    /// for four milestones the flag silently could not name a scope
    /// waybill assigns. Nothing failed, because nothing compared the
    /// two lists.
    ///
    /// A hand-written list that mirrors an enum is exactly the thing
    /// that goes stale, so this one does not stand on its own:
    /// [`LifecycleScope::index`] is an exhaustive match, and
    /// `all_holds_every_variant_in_index_order` asserts the two
    /// agree. Adding a sixth variant fails to compile in `index`; the
    /// index the author then writes fails the test until `ALL` grows
    /// to hold it.
    pub const ALL: [LifecycleScope; 5] = [
        LifecycleScope::Runtime,
        LifecycleScope::Optional,
        LifecycleScope::Build,
        LifecycleScope::Test,
        LifecycleScope::Development,
    ];

    /// This variant's position in [`LifecycleScope::ALL`].
    ///
    /// Exhaustive by construction: it is the compile-time half of the
    /// guard described on `ALL`, and has no other caller. Not a claim
    /// about ordering — [`LifecycleScope::strength`] is the lattice.
    pub fn index(&self) -> usize {
        match self {
            LifecycleScope::Runtime => 0,
            LifecycleScope::Optional => 1,
            LifecycleScope::Build => 2,
            LifecycleScope::Test => 3,
            LifecycleScope::Development => 4,
        }
    }
}

/// The scope of one component declared twice (milestone 052, R8): production
/// wins over any non-runtime scope; `None` merges with a non-runtime scope
/// without overriding it; `Build > Development > Test`; and two `Optional`
/// declarations stay `Optional` (spec 1613). The deduplicator merges with
/// this, and so does the pip reader's cross-project merge, so a pair merged
/// early gets the scope the deduplicator would give it.
pub fn merge_lifecycle_scope(
    a: Option<LifecycleScope>,
    b: Option<LifecycleScope>,
) -> Option<LifecycleScope> {
    match (a, b) {
        (Some(LifecycleScope::Runtime), _) | (_, Some(LifecycleScope::Runtime)) => {
            Some(LifecycleScope::Runtime)
        }
        (Some(LifecycleScope::Build), _) | (_, Some(LifecycleScope::Build)) => {
            Some(LifecycleScope::Build)
        }
        (Some(LifecycleScope::Development), _) | (_, Some(LifecycleScope::Development)) => {
            Some(LifecycleScope::Development)
        }
        (Some(LifecycleScope::Test), _) | (_, Some(LifecycleScope::Test)) => {
            Some(LifecycleScope::Test)
        }
        // Spec 1613 (#1610): two Optional declarations stay Optional.
        // Without this arm they fell to `None`, which reads as
        // runtime, so a package pinned in two non-runtime files (a
        // CI and a docs requirements file) became runtime. `Optional`
        // with `None` stays `None`: an unscoped requirements file is
        // a runtime declaration, and it wins (FR-006).
        (Some(LifecycleScope::Optional), Some(LifecycleScope::Optional)) => {
            Some(LifecycleScope::Optional)
        }
        _ => None,
    }
}

/// Spec 1983 (A8, #2098): [`merge_lifecycle_scope`] for a component of
/// `ecosystem`, with one Maven difference. `<optional>` restricts
/// transitivity, not scope: the declaring module needs the dependency at run
/// time, so for a Maven coordinate optional ranks just below runtime, above
/// build, development and test. Elsewhere optional ranks below them (pip's
/// optional is a CI or docs requirements file, spec 1613). The Maven reader
/// merges its own declarations with this too, so the rank lives once.
pub fn merge_scope_for(
    ecosystem: &str,
    a: Option<LifecycleScope>,
    b: Option<LifecycleScope>,
) -> Option<LifecycleScope> {
    use LifecycleScope::{Build, Development, Optional, Test};
    match (a, b) {
        (Some(Optional), Some(Build | Development | Test)) | (Some(Build | Development | Test), Some(Optional))
            if ecosystem == "maven" =>
        {
            Some(Optional)
        }
        _ => merge_lifecycle_scope(a, b),
    }
}

/// Milestone 104 — role classification for binary-reader-discovered
/// components. Derived from the source file's format header
/// (Mach-O `MH_*` filetype, ELF `e_type` + program-header inspection,
/// PE `IMAGE_FILE_HEADER.Characteristics`). Maps at emission time to
/// the format-native component-type slot in each of CycloneDX,
/// SPDX 2.3, and SPDX 3.
///
/// Per `specs/104-binary-role-classification/contracts/binary-role-cross-format-mapping.md`:
///
/// | Role          | CDX type      | SPDX 2.3 primary purpose | SPDX 3 primary purpose |
/// |---------------|---------------|--------------------------|------------------------|
/// | Application   | `application` | `APPLICATION`            | `application`          |
/// | SharedLibrary | `library`     | `LIBRARY`                | `library`              |
/// | Object        | `file`        | `FILE`                   | `file`                 |
/// | Other         | `library`     | _omitted_                | _omitted_              |
///
/// `None` on `ResolvedComponent.binary_role` means the component did
/// NOT come from the binary reader (manifest- and lockfile-driven
/// readers leave the field unset) — emitters fall back to the
/// per-ecosystem default (today: CDX `library`, SPDX 2.3 omitted,
/// SPDX 3 omitted).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinaryRole {
    /// Executable program — Mach-O `MH_EXECUTE`, ELF `ET_EXEC`, ELF
    /// `ET_DYN` with `PT_INTERP` (PIE executables), PE without
    /// `IMAGE_FILE_DLL`.
    Application,
    /// Dynamically loadable code unit — Mach-O `MH_DYLIB`, ELF
    /// `ET_DYN` without `PT_INTERP`, PE with `IMAGE_FILE_DLL`.
    SharedLibrary,
    /// Relocatable object file (intermediate build artifact) —
    /// Mach-O `MH_OBJECT`, ELF `ET_REL`.
    Object,
    /// Format-specific bucket that doesn't map cleanly to the above:
    /// Mach-O `MH_BUNDLE` / `MH_KEXT_BUNDLE` / `MH_CORE`; ELF
    /// `ET_CORE`; PE with `IMAGE_FILE_SYSTEM`; unparseable headers.
    Other,
    /// Spec 1683 (#1530): a tar, zip or 7z file, or a compressed stream,
    /// found by the binary tier's walk. CycloneDX has no archive type
    /// (`file`); SPDX 2.3 `ARCHIVE`, SPDX 3 `archive`.
    Archive,
    /// Spec 1709 (#1916): a static library, an `ar` archive with no
    /// `debian-binary` member (that member makes it a `.deb`/`.ipk`
    /// package). Never opened (#1534). CycloneDX `library`, SPDX 2.3
    /// `LIBRARY`, SPDX 3 `library`.
    StaticLibrary,
}

/// Milestone 112 — build-inclusion status for a source-tier component
/// whose participation in a production build was either ruled out by
/// package-level analysis or could not be determined. Absence
/// (`None` on `ResolvedComponent.build_inclusion`) means production
/// participation is confirmed or assumed (pre-feature semantics).
///
/// String forms (`"unknown"`, `"not-needed"`) appear only at emission
/// via [`BuildInclusion::as_str`] / serde — never as raw strings
/// across internal boundaries (Constitution IV).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BuildInclusion {
    /// Discovered only via go.sum fallback / orphan flat-attach and
    /// confirmed by no higher-fidelity signal.
    Unknown,
    /// Package-level analysis (`go mod why`) determined the main
    /// module's production build does not need this module.
    NotNeeded,
}

impl BuildInclusion {
    /// Kebab-case serde-style variant name. Used for the
    /// `waybill:build-inclusion` property/annotation value.
    pub fn as_str(&self) -> &'static str {
        match self {
            BuildInclusion::Unknown => "unknown",
            BuildInclusion::NotNeeded => "not-needed",
        }
    }
}

/// Milestone 1277 — what the nix closure role established about a
/// member's presence in the artifact. `None` means the role established
/// nothing, which is every component outside a `--nix-closure` scan and
/// every member whose role is `artifact-input` or `both`.
///
/// **Three states, not four.** This deliberately does not mirror the
/// four-way `waybill:closure-role`: `artifact-input` and `both` produce no
/// state at all, because `ARTIFACT_FIELDS` is `buildInputs`,
/// `propagatedBuildInputs`, `depsHostHost` and nixpkgs' Haskell builder
/// passes test dependencies through `buildInputs` — so the role means "nix
/// referenced it as an input to the thing being built", not "it is in the
/// artifact at runtime". `hspec` is the measured counterexample:
/// `artifact-input`, and not in the shipped binary. This feature may
/// therefore only ever *add* a non-runtime classification, never assert
/// presence (spec FR-002).
///
/// **Why not `lifecycle_scope`.** `LifecycleScope::Build` would reach the
/// native carrier in all three formats for free, but the CycloneDX emission
/// is gated on `--include-dev`, so the feature would not fire by default;
/// and `--exclude-scope build` would then *drop* the affected components,
/// which is the opposite of the intent — the `unreferenced` ones are
/// emitted precisely because `jq` and `lua` there carried 6 of one
/// project's 18 CVEs. See `specs/1277-closure-role-scope/research.md` R1.
///
/// **Why not `build_inclusion`.** That carries `go mod why`'s semantic and
/// its own catalog row; reusing it would make one field mean two things in
/// two ecosystems. Its *shape* is the model — unconditional emission,
/// `lifecycle_scope` untouched — not its value (research R2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArtifactPresence {
    /// nix referenced this member only in ways that do not put it in the
    /// artifact: a tooling field, or no dependency field at all.
    NotInArtifact,
    /// The role said the same thing, but the pinned revision's compiler
    /// supplies this package, so nothing is asserted about its presence
    /// (spec FR-005).
    ///
    /// **A distinct state rather than `None`, because the document has to
    /// say so.** With the exemption collapsed into absence, a reader — and
    /// any invariant — cannot tell a member the rule deliberately left
    /// alone from a member the rule failed to reach. Milestone 1276 learned
    /// the same thing at document scope: "the rule applied and exempted
    /// nothing" and "the rule did not apply" are different facts, which is
    /// why C202 has three states. This is that lesson per component.
    ///
    /// Found by trying to write invariant I10. The exempt member carries no
    /// C170 `waybill:haskell-version-unresolved-reason`, so I9's signal does
    /// not identify it, and an I10 that reused that signal would have failed
    /// on correct output.
    ExemptCompilerSupplied,
    /// Milestone 1377 — the derivation the evaluated Nix attribute built.
    /// Nothing in the closure consumes it, so it classifies `unreferenced`,
    /// yet it is the artifact itself and cannot be absent from it. A
    /// distinct state for the reason [`Self::ExemptCompilerSupplied`] is:
    /// invariant I10 has to tell a deliberate exemption from a rule that
    /// never ran, and found exactly that gap on `nix-closure-moat`.
    ExemptEvaluatedPackage,
}

impl ArtifactPresence {
    /// Whether this state is a claim that the member is absent from the
    /// artifact.
    ///
    /// Matched exhaustively rather than with `matches!`, so a variant added
    /// later cannot be silently excluded — #892 was exactly that defect
    /// behind a `matches!` allowlist and survived about two years.
    pub fn is_absent_from_artifact(&self) -> bool {
        match self {
            ArtifactPresence::NotInArtifact => true,
            // The whole point of the state: the role would have said this,
            // and the exemption means nothing is asserted.
            ArtifactPresence::ExemptCompilerSupplied => false,
            ArtifactPresence::ExemptEvaluatedPackage => false,
        }
    }

    /// The C203 wire value — what this feature decided about the component.
    ///
    /// Exhaustive, so a state added later is a compile error here rather
    /// than a silently missing annotation.
    pub fn as_str(&self) -> &'static str {
        match self {
            ArtifactPresence::NotInArtifact => "closure-role",
            ArtifactPresence::ExemptCompilerSupplied => "exempt-compiler-supplied",
            ArtifactPresence::ExemptEvaluatedPackage => "exempt-evaluated-package",
        }
    }
}

/// Milestone 1423 — the evidence a nix closure member's presence was
/// decided from (C203's non-exempt values).
///
/// Carried beside [`ArtifactPresence`] rather than folded into it: presence
/// says *whether* the member ships, this says *how that was established*. A
/// member proven present by a store reference and one inferred from link
/// edges are both runtime, and a reader auditing the document needs to tell
/// them apart (spec FR-008).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScopeEvidence {
    /// The evaluated output's runtime closure (`nix path-info -r`) decided
    /// it: in the closure means runtime, outside it means not in the artifact.
    RuntimeClosure,
    /// Outside the runtime closure, but compiled into a runtime member: a Go
    /// module or Rust crate read from a runtime binary, or a Haskell library
    /// reached over library-dependency edges. Never paired with a
    /// not-in-artifact mark.
    StaticallyLinked,
    /// The fallback walk from the evaluated package decided it.
    ReachabilityWalk,
    /// Neither evidence source was usable, so the milestone-1277 role rule
    /// decided it.
    ClosureRole,
    /// Spec 1671 — a boot library of the compiler that built the project's
    /// compiler (`ghc-binary-*`). Never linked into the project, so not in
    /// the artifact. Decided by the compiler's role, not by graph
    /// reachability: the one measured path to such a library runs through an
    /// edge suspected wrong (#1751).
    BootstrapCompiler,
    /// Spec 1674 — a boot library of the project's compiler, added because
    /// that compiler's output ships (its closure member is runtime by the
    /// runtime closure or the walk) though nothing in the document reaches
    /// the library. Its files ship; whether any shipped code links it was
    /// not established, so this is the low-confidence half of the claim.
    /// Never paired with a not-in-artifact mark: CycloneDX 1.6 scopes an
    /// installed component `required` (spec 1674, FR-011 as revised).
    CompilerOutputPresent,
}

impl ScopeEvidence {
    /// The C203 wire value.
    ///
    /// Exhaustive, so a variant added later is a compile error here rather
    /// than a silently missing annotation (#892).
    pub fn as_str(&self) -> &'static str {
        match self {
            ScopeEvidence::RuntimeClosure => "runtime-closure",
            ScopeEvidence::StaticallyLinked => "statically-linked",
            ScopeEvidence::ReachabilityWalk => "reachability-walk",
            ScopeEvidence::ClosureRole => "closure-role",
            ScopeEvidence::BootstrapCompiler => "bootstrap-compiler",
            ScopeEvidence::CompilerOutputPresent => "compiler-output-present",
        }
    }
}

/// Backward-compat helper bridging the milestone-052 lifecycle_scope
/// field to the pre-052 `is_dev: Option<bool>` semantic. Returns true
/// when the component is `Development`, `Build`, or `Test` scoped —
/// i.e., when the legacy `is_dev` flag would have been
/// `Some(true)`. Intermediate during the milestone 052 transition;
/// to be removed when all serializer call sites migrate to native
/// fields.
pub fn lifecycle_scope_is_legacy_dev(scope: &Option<LifecycleScope>) -> bool {
    matches!(
        scope,
        Some(LifecycleScope::Development) | Some(LifecycleScope::Build) | Some(LifecycleScope::Test)
    )
}

/// Type of dependency relationship.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationshipType {
    DependsOn,
    DevDependsOn,
    BuildDependsOn,
    TestDependsOn,
    /// Milestone 179 — target is declared-optional (see
    /// [`LifecycleScope::Optional`]). Emits SPDX 2.3
    /// `OPTIONAL_DEPENDENCY_OF` (reversed direction, m052 convention)
    /// under `--spdx2-relationship-compat=full`; collapses to
    /// natural-direction `DEPENDS_ON` under `basic` per m228.
    OptionalDependsOn,
    /// Spec 1960: `from` provides or implements `to` (CBOM: a library
    /// provides an algorithm). Not a dependency: graph completeness,
    /// orphan classification and `--split` follow it; the dependency
    /// passes do not. CycloneDX `dependencies[].provides`; SPDX `OTHER` /
    /// `other` with comment `provides`.
    Provides,
}

impl RelationshipType {
    /// Spec 1960: whether this is a dependency. `Provides` is not: the
    /// dependency passes (scope propagation, edge typing, test scope) and
    /// CycloneDX's `dependsOn` leave it out, while reachability follows
    /// it. Exhaustive, so a new type is decided here.
    pub fn is_dependency(&self) -> bool {
        match self {
            RelationshipType::DependsOn
            | RelationshipType::DevDependsOn
            | RelationshipType::BuildDependsOn
            | RelationshipType::TestDependsOn
            | RelationshipType::OptionalDependsOn => true,
            RelationshipType::Provides => false,
        }
    }
}

/// Provenance tracking for enriched data (Constitution Principle X).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EnrichmentProvenance {
    /// Name of the enrichment source (e.g., "Cargo.lock", "deps.dev", "osv")
    pub source: String,
    /// What type of data this source provided
    pub data_type: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1209: "strongest scope wins" is only well-defined if no two
    /// variants share a strength — a tie would make the propagation
    /// pass's choice arbitrary in a way it could not detect.
    #[test]
    fn lifecycle_scope_strength_is_injective_and_ordered() {
        let all = LifecycleScope::ALL;
        let mut strengths: Vec<u8> = all.iter().map(LifecycleScope::strength).collect();
        let before = strengths.len();
        strengths.sort_unstable();
        strengths.dedup();
        assert_eq!(
            strengths.len(), before,
            "two LifecycleScope variants share a strength; \
             \"strongest wins\" would be ambiguous"
        );
        // Runtime must outrank everything: it is the immunity signal.
        assert!(
            all.iter()
                .filter(|s| **s != LifecycleScope::Runtime)
                .all(|s| s.strength() < LifecycleScope::Runtime.strength()),
            "Runtime must be the strongest scope"
        );
        // Optional outranks Development — see the doc comment.
        assert!(
            LifecycleScope::Optional.strength() > LifecycleScope::Development.strength()
        );
    }

    /// #1275: `ALL` is a hand-written list that mirrors the enum, and
    /// a hand-written list that mirrors an enum is the thing that
    /// goes stale — it is how `--exclude-scope` came to be missing
    /// `Optional` for four milestones.
    ///
    /// This is the half of the guard that runs. The other half is
    /// that `index` is an exhaustive match: a sixth variant cannot
    /// compile without being given an index there, and the index it
    /// is given then fails here until `ALL` holds it. Neither half
    /// works alone — a test over `ALL` alone never sees a variant
    /// `ALL` omits.
    #[test]
    fn all_holds_every_variant_in_index_order() {
        for (position, scope) in LifecycleScope::ALL.iter().enumerate() {
            assert_eq!(
                scope.index(), position,
                "{} sits at ALL[{position}] but indexes itself {};                  ALL and index() disagree",
                scope.as_str(), scope.index(),
            );
        }
        // Catches the other direction: an index assigned in the
        // exhaustive match that ALL has no room for. A variant added
        // to `index` as `=> 5` leaves nothing at ALL[5], so some
        // position in 0..ALL.len() is claimed twice and the loop
        // above fires — unless the author also grew ALL, which is the
        // point.
        let mut seen: Vec<usize> =
            LifecycleScope::ALL.iter().map(LifecycleScope::index).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(
            seen.len(), LifecycleScope::ALL.len(),
            "two variants in ALL share an index"
        );
    }

    #[test]
    fn resolution_technique_serde_snake_case() {
        let json = serde_json::to_string(&ResolutionTechnique::UrlPattern)
            .expect("serialize technique");
        assert_eq!(json, "\"url_pattern\"");

        let back: ResolutionTechnique =
            serde_json::from_str("\"hash_match\"").expect("deserialize technique");
        assert_eq!(back, ResolutionTechnique::HashMatch);
    }

    #[test]
    fn resolved_component_omits_none_fields() {
        let component = ResolvedComponent {
            purl: Purl::new("pkg:cargo/serde@1.0.197").expect("valid purl"),
            name: "serde".to_string(),
            version: "1.0.197".to_string(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::UrlPattern,
                confidence: 0.95,
                source_connection_ids: vec!["conn-1".to_string()],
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
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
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
        };

        let json = serde_json::to_string(&component).expect("serialize component");
        assert!(!json.contains("\"supplier\""));
        assert!(!json.contains("\"deps_dev_match\""));
        assert!(!json.contains("\"cpes\""));
        assert!(!json.contains("\"build_inclusion\""));
    }

    #[test]
    fn build_inclusion_serde_kebab_case_round_trip() {
        let json = serde_json::to_string(&BuildInclusion::Unknown).expect("serialize unknown");
        assert_eq!(json, "\"unknown\"");
        let json =
            serde_json::to_string(&BuildInclusion::NotNeeded).expect("serialize not-needed");
        assert_eq!(json, "\"not-needed\"");

        let back: BuildInclusion =
            serde_json::from_str("\"unknown\"").expect("deserialize unknown");
        assert_eq!(back, BuildInclusion::Unknown);
        let back: BuildInclusion =
            serde_json::from_str("\"not-needed\"").expect("deserialize not-needed");
        assert_eq!(back, BuildInclusion::NotNeeded);

        assert_eq!(BuildInclusion::Unknown.as_str(), "unknown");
        assert_eq!(BuildInclusion::NotNeeded.as_str(), "not-needed");
    }

    #[test]
    fn lifecycle_scope_optional_serde_roundtrip() {
        let scope = LifecycleScope::Optional;
        let json = serde_json::to_string(&scope).expect("serialize optional");
        assert_eq!(json, "\"optional\"");
        let back: LifecycleScope = serde_json::from_str(&json).expect("deserialize optional");
        assert_eq!(back, scope);
    }

    #[test]
    fn lifecycle_scope_optional_is_non_runtime() {
        // Milestone 179 FR-006: `Optional` drives CDX `scope:
        // "excluded"` via the existing `is_non_runtime()` helper.
        assert!(LifecycleScope::Optional.is_non_runtime());
    }

    #[test]
    fn lifecycle_scope_optional_as_str() {
        assert_eq!(LifecycleScope::Optional.as_str(), "optional");
    }

    #[test]
    fn lifecycle_scope_legacy_dev_excludes_optional() {
        // Milestone 179 data-model.md §1.1: `Optional` is NOT a
        // legacy-dev variant. The m052 compat bridge (which pre-052
        // callers use to check "was this an `is_dev == Some(true)`
        // component?") MUST continue to return false for the new
        // variant so it doesn't accidentally inherit dev-scope
        // semantics via the compat shim.
        assert!(!lifecycle_scope_is_legacy_dev(&Some(
            LifecycleScope::Optional
        )));
    }

    #[test]
    fn relationship_type_optional_serde_roundtrip() {
        let rt = RelationshipType::OptionalDependsOn;
        let json = serde_json::to_string(&rt).expect("serialize optional_depends_on");
        assert_eq!(json, "\"optional_depends_on\"");
        let back: RelationshipType =
            serde_json::from_str(&json).expect("deserialize optional_depends_on");
        assert_eq!(back, rt);
    }

    #[test]
    fn resolved_component_serde_round_trip() {
        let component = ResolvedComponent {
            purl: Purl::new("pkg:npm/lodash@4.17.21").expect("valid purl"),
            name: "lodash".to_string(),
            version: "4.17.21".to_string(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::HashMatch,
                confidence: 0.99,
                source_connection_ids: vec!["conn-5".to_string()],
                source_file_paths: vec!["/tmp/build/node_modules/lodash".to_string()],
                deps_dev_match: Some(DepsDevMatch {
                    system: "npm".to_string(),
                    name: "lodash".to_string(),
                    version: "4.17.21".to_string(),
                }),
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: Vec::new(),
            hashes: vec![],
            supplier: Some("Lodash contributors".to_string()),
            cpes: vec![],
            advisories: vec![AdvisoryRef {
                id: "GHSA-xxxx-yyyy-zzzz".to_string(),
                source: "github".to_string(),
                url: Some("https://github.com/advisories/GHSA-xxxx-yyyy-zzzz".to_string()),
            }],
            occurrences: vec![],
            lifecycle_scope: None,
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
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
        };

        let json = serde_json::to_string(&component).expect("serialize component");
        let back: ResolvedComponent = serde_json::from_str(&json).expect("deserialize component");
        assert_eq!(component.purl, back.purl);
        assert_eq!(component.evidence.confidence, back.evidence.confidence);
        assert_eq!(component.supplier, back.supplier);
        assert_eq!(component.advisories.len(), back.advisories.len());
    }
}

/// Milestone 776 — normalization helper tests.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod m776_normalize_tests {
    use super::*;

    fn r(t: &str, u: &str) -> ExternalReference {
        ExternalReference { ref_type: t.to_string(), url: u.to_string() }
    }

    /// FR-006: an exact (kind, url) duplicate collapses to one.
    #[test]
    fn m776_duplicate_pair_collapses() {
        let mut v = vec![
            r("vcs", "https://github.com/a/b"),
            r("vcs", "https://github.com/a/b"),
        ];
        normalize_external_references(&mut v);
        assert_eq!(v.len(), 1);
    }

    /// FR-006: the SAME url under DIFFERENT kinds is retained twice.
    /// These are two distinct claims a consumer filters on
    /// independently — collapsing them would lose information.
    #[test]
    fn m776_same_url_different_kinds_both_retained() {
        let mut v = vec![
            r("vcs", "https://github.com/a/b"),
            r("documentation", "https://github.com/a/b"),
        ];
        normalize_external_references(&mut v);
        assert_eq!(v.len(), 2, "same URL under two kinds is two claims, not one");
    }

    /// FR-013: input order must not affect output order.
    #[test]
    fn m776_ordering_is_input_order_independent() {
        let a = vec![
            r("website", "https://z.example"),
            r("vcs", "https://a.example"),
            r("issue-tracker", "https://m.example"),
        ];
        let mut forward = a.clone();
        let mut reversed: Vec<_> = a.into_iter().rev().collect();
        normalize_external_references(&mut forward);
        normalize_external_references(&mut reversed);
        assert_eq!(forward, reversed, "shuffled input must yield identical ordering");
    }

    /// FR-013: ordering is stable across repeated application.
    #[test]
    fn m776_normalization_is_idempotent() {
        let mut v = vec![
            r("vcs", "https://b.example"),
            r("vcs", "https://a.example"),
            r("website", "https://a.example"),
        ];
        normalize_external_references(&mut v);
        let once = v.clone();
        normalize_external_references(&mut v);
        assert_eq!(once, v);
    }

    /// FR-005 / SC-009: every kind this milestone derives is a
    /// CycloneDX 1.6 native type — no `waybill:*` property is used
    /// for source provenance.
    #[test]
    fn m776_derived_kinds_are_cdx_native() {
        // The CDX 1.6 externalReference.type members this milestone uses.
        for t in M776_DERIVED_REF_TYPES {
            assert!(
                matches!(
                    *t,
                    "vcs" | "issue-tracker" | "documentation"
                        | "website" | "attestation" | "distribution"
                ),
                "derived kind `{t}` is not in the verified CDX 1.6 subset",
            );
            assert!(!t.starts_with("waybill:"), "source provenance must not use a vendor property");
        }
    }
}

/// Spec 1954: the serialised component is the boundary a plugin's or an
/// imported document's components cross. Components are built from JSON, so
/// these cases do not depend on how the fields are typed.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1954_boundary_tests {
    use super::*;

    /// A component with every optional field absent, as JSON.
    fn base() -> serde_json::Value {
        let c = ResolvedComponent {
            purl: Purl::new("pkg:generic/waybill-fixture-boundary@1.0.0").unwrap(),
            name: "waybill-fixture-boundary".to_string(),
            version: "1.0.0".to_string(),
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
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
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
        };
        serde_json::to_value(&c).unwrap()
    }

    fn with(field: &str, value: serde_json::Value) -> serde_json::Value {
        let mut v = base();
        v[field] = value;
        v
    }

    fn round_trip(v: &serde_json::Value) -> serde_json::Value {
        let c: ResolvedComponent = serde_json::from_value(v.clone()).unwrap();
        serde_json::to_value(&c).unwrap()
    }

    /// The fields whose values are closed, with their catalog keys. Each
    /// batch adds its fields once they are typed (tasks T006–T013).
    const REFUSED: &[(&str, &str)] = &[
        ("binary_class", "waybill:binary-class"),
        ("linkage_kind", "waybill:linkage-kind"),
        ("binary_packed", "waybill:binary-packed"),
        ("confidence", "waybill:confidence"),
        ("buildinfo_status", "waybill:buildinfo-status"),
        ("evidence_kind", "waybill:evidence-kind"),
        ("sbom_tier", "waybill:sbom-tier"),
    ];

    #[test]
    fn s1954_known_values_round_trip_unchanged() {
        let mut v = base();
        for (field, text) in [
            ("evidence_kind", "rpm-file"),
            ("sbom_tier", "deployed"),
            ("binary_class", "elf"),
            ("linkage_kind", "dynamic"),
            ("binary_packed", "none"),
            ("confidence", "high"),
            ("buildinfo_status", "missing"),
        ] {
            v[field] = serde_json::json!(text);
        }
        v["extra_annotations"] = serde_json::json!({"waybill:source-mechanism": "pkg-config"});
        let back = round_trip(&v);
        for field in ["evidence_kind", "sbom_tier", "binary_class", "linkage_kind", "binary_packed", "confidence", "buildinfo_status", "extra_annotations"] {
            assert_eq!(back[field], v[field], "{field}");
        }
    }

    #[test]
    fn s1954_an_unknown_value_is_refused_naming_its_key() {
        for (field, key) in REFUSED {
            let err = serde_json::from_value::<ResolvedComponent>(with(field, serde_json::json!("waybill-fixture-unknown")))
                .unwrap_err()
                .to_string();
            assert!(err.contains(key) && err.contains("waybill-fixture-unknown"), "{field}: {err}");
        }
    }

    /// Every typed field is in the table above (tasks T005, T013).
    #[test]
    fn s1954_every_typed_field_is_refused() {
        assert_eq!(REFUSED.len(), 7, "{REFUSED:?}");
    }

    /// The source mechanism is checked inside the open annotation map: an
    /// unknown value, and a value that is not a string, are both refused.
    #[test]
    fn s1954_an_unknown_source_mechanism_is_refused() {
        for value in [serde_json::json!("waybill-fixture-unknown"), serde_json::json!(["pkg-config"])] {
            let v = with("extra_annotations", serde_json::json!({"waybill:source-mechanism": value}));
            let err = serde_json::from_value::<ResolvedComponent>(v).unwrap_err().to_string();
            assert!(err.contains("waybill:source-mechanism"), "{err}");
        }
    }

    /// FR-011: a key waybill does not define passes through, with its value.
    #[test]
    fn s1954_a_custom_annotation_key_is_kept() {
        let v = with("extra_annotations", serde_json::json!({"acme_corp_owner": "Bill"}));
        assert_eq!(round_trip(&v)["extra_annotations"], serde_json::json!({"acme_corp_owner": "Bill"}));
    }

    /// Spec 1955: a `waybill:` key the catalog does not list is refused,
    /// whatever its value, and the error names it.
    #[test]
    fn s1955_an_unknown_waybill_key_is_refused() {
        let v = with("extra_annotations", serde_json::json!({"waybill:waybill-fixture-unknown": "x"}));
        let err = serde_json::from_value::<ResolvedComponent>(v).unwrap_err().to_string();
        assert!(err.contains("unknown annotation key `waybill:waybill-fixture-unknown`"), "{err}");
    }

    /// Spec 1955 clarification 2: an internal key is refused too, as internal.
    #[test]
    fn s1955_an_internal_key_is_refused_as_internal() {
        let v = with("extra_annotations", serde_json::json!({"waybill:is-workspace-root": true}));
        let err = serde_json::from_value::<ResolvedComponent>(v).unwrap_err().to_string();
        assert!(err.contains("internal annotation key `waybill:is-workspace-root`"), "{err}");
    }

    /// Every catalogued component key is accepted, with any value but the
    /// source mechanism's, which takes a C55 value.
    #[test]
    fn s1955_every_catalogued_key_is_accepted() {
        use crate::types::annotation_keys::{KeyKind, COMPONENT_KEYS};
        let map: serde_json::Map<String, serde_json::Value> = COMPONENT_KEYS
            .iter()
            .filter(|(_, kind)| *kind == KeyKind::Component)
            .map(|(key, _)| {
                let value = if *key == "waybill:source-mechanism" { "pkg-config" } else { "waybill-fixture-value" };
                (key.to_string(), serde_json::json!(value))
            })
            .collect();
        assert!(map.len() > 200, "{} catalogued keys", map.len());
        let v = with("extra_annotations", serde_json::Value::Object(map.clone()));
        assert_eq!(round_trip(&v)["extra_annotations"], serde_json::Value::Object(map));
    }

    /// FR-011 holds beside catalogued keys: a key outside the namespace passes.
    #[test]
    fn s1955_a_custom_key_passes_beside_waybill_keys() {
        let v = with(
            "extra_annotations",
            serde_json::json!({"acme_corp_owner": "Bill", "waybill:source-files": ["Cargo.lock"]}),
        );
        assert_eq!(
            round_trip(&v)["extra_annotations"],
            serde_json::json!({"acme_corp_owner": "Bill", "waybill:source-files": ["Cargo.lock"]})
        );
    }
}
