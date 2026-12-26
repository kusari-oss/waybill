//! Spec 1954 (#1835 item 1): the closed vocabularies a component carries.
//!
//! Each type is one catalog row's vocabulary (`docs/reference/sbom-format-mapping.md`).
//! A value's text is written once, in [`vocabulary!`], and serialisation,
//! display and parsing all go through it, so the wire form and the code cannot
//! disagree. Parsing any other text fails with [`UnknownValue`], which names
//! the row's key and the value. That is how a deserialised component, the
//! boundary a plugin's or an imported document's components cross, refuses an
//! unknown value in every build profile.
//!
//! Only the values are closed. A component's annotation map stays open: keys
//! waybill does not define pass through (spec FR-011).

use std::collections::BTreeMap;

/// A text that is not a value of the vocabulary named by its catalog key.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown value `{value}` for {vocabulary}; expected one of: {}", expected.join(", "))]
pub struct UnknownValue {
    /// The catalog key of the vocabulary, for example `waybill:evidence-kind`.
    pub vocabulary: &'static str,
    /// The text that matched no value.
    pub value: String,
    /// The vocabulary's values, for the message.
    pub expected: &'static [&'static str],
}

macro_rules! vocabulary {
    (
        $(#[$meta:meta])*
        $name:ident = $key:literal {
            $( $(#[$vmeta:meta])* $variant:ident => $text:literal ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name {
            $( $(#[$vmeta])* $variant ),+
        }

        impl $name {
            /// The catalog key whose values this type holds.
            pub const KEY: &'static str = $key;
            /// Every value, in declaration order.
            pub const ALL: &'static [$name] = &[ $( $name::$variant ),+ ];
            /// Every value's text, in declaration order.
            pub const TEXTS: &'static [&'static str] = &[ $( $text ),+ ];

            /// The value's text, as every document writes it.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $( $name::$variant => $text ),+
                }
            }
        }

        impl core::str::FromStr for $name {
            type Err = UnknownValue;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $( $text => Ok($name::$variant), )+
                    _ => Err(UnknownValue { vocabulary: $key, value: s.to_string(), expected: Self::TEXTS }),
                }
            }
        }

        impl core::fmt::Display for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                text.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}

vocabulary! {
    /// How a component was found (C4).
    EvidenceKind = "waybill:evidence-kind" {
        // Binary readers.
        CargoAuditable => "cargo-auditable",
        DynamicLinkage => "dynamic-linkage",
        ElfNotePackage => "elf-note-package",
        /// Spec 1534: a bundled tree named by embedded source paths.
        EmbeddedSourcePath => "embedded-source-path",
        EmbeddedVersionString => "embedded-version-string",
        JdkRuntimeCollapsed => "jdk-runtime-collapsed",
        PythonStdlibCollapsed => "python-stdlib-collapsed",
        SymbolFingerprint => "symbol-fingerprint",
        // Package databases, lockfiles and manifests.
        AlpmLocalDb => "alpm-local-db",
        AppSrc => "app-src",
        BrewCaskMetadata => "brew-cask-metadata",
        BrewInstallReceipt => "brew-install-receipt",
        CabalFreeze => "cabal-freeze",
        CabalPkgDescriptor => "cabal-pkg-descriptor",
        CocoapodsManifestLock => "cocoapods-manifest-lock",
        CocoapodsPodfileLock => "cocoapods-podfile-lock",
        CocoapodsPodfile => "cocoapods-podfile",
        ComposerInstalledJson => "composer-installed-json",
        ComposerJson => "composer-json",
        ComposerLock => "composer-lock",
        /// Spec 1970: a cached `.crate`, read from its own `Cargo.toml`.
        CrateFile => "crate-file",
        /// Spec 1970: a cached `.gem`, read from its own `metadata.gz`.
        GemFile => "gem-file",
        HelmChartLock => "helm-chart-lock",
        HelmChartYaml => "helm-chart-yaml",
        HelmTemplateImageRef => "helm-template-image-ref",
        /// Milestone 1273: a component described from a `package.yaml`.
        HpackManifest => "hpack-manifest",
        IpkFile => "ipk-file",
        MixExs => "mix-exs",
        MixLock => "mix-lock",
        NixFlakeLock => "nix-flake-lock",
        OpkgStatusDb => "opkg-status-db",
        PubspecLock => "pubspec-lock",
        PubspecYaml => "pubspec-yaml",
        RebarConfig => "rebar-config",
        RebarLock => "rebar-lock",
        RpmFile => "rpm-file",
        RpmdbSqlite => "rpmdb-sqlite",
        SbtBuild => "sbt-build",
        SbtLock => "sbt-lock",
        StackYamlLock => "stack-yaml-lock",
    }
}

impl EvidenceKind {
    /// Whether a binary reader produced the component, from a binary found by
    /// walking the tree. The #759 workspace tagger and the identity technique
    /// (spec 1648) both decide on it.
    pub const fn is_binary(self) -> bool {
        match self {
            EvidenceKind::CargoAuditable
            | EvidenceKind::DynamicLinkage
            | EvidenceKind::ElfNotePackage
            | EvidenceKind::EmbeddedSourcePath
            | EvidenceKind::EmbeddedVersionString
            | EvidenceKind::JdkRuntimeCollapsed
            | EvidenceKind::PythonStdlibCollapsed
            | EvidenceKind::SymbolFingerprint => true,
            EvidenceKind::AlpmLocalDb
            | EvidenceKind::AppSrc
            | EvidenceKind::BrewCaskMetadata
            | EvidenceKind::BrewInstallReceipt
            | EvidenceKind::CabalFreeze
            | EvidenceKind::CabalPkgDescriptor
            | EvidenceKind::CocoapodsManifestLock
            | EvidenceKind::CocoapodsPodfileLock
            | EvidenceKind::CocoapodsPodfile
            | EvidenceKind::ComposerInstalledJson
            | EvidenceKind::ComposerJson
            | EvidenceKind::ComposerLock
            | EvidenceKind::CrateFile
            | EvidenceKind::GemFile
            | EvidenceKind::HelmChartLock
            | EvidenceKind::HelmChartYaml
            | EvidenceKind::HelmTemplateImageRef
            | EvidenceKind::HpackManifest
            | EvidenceKind::IpkFile
            | EvidenceKind::MixExs
            | EvidenceKind::MixLock
            | EvidenceKind::NixFlakeLock
            | EvidenceKind::OpkgStatusDb
            | EvidenceKind::PubspecLock
            | EvidenceKind::PubspecYaml
            | EvidenceKind::RebarConfig
            | EvidenceKind::RebarLock
            | EvidenceKind::RpmFile
            | EvidenceKind::RpmdbSqlite
            | EvidenceKind::SbtBuild
            | EvidenceKind::SbtLock
            | EvidenceKind::StackYamlLock => false,
        }
    }

    /// Whether the component came from a package archive sitting in the
    /// tree (an `.rpm` or `.ipk` file), which loses to an installed
    /// database's entry for the same PURL (milestone 169 FR-016). Every kind
    /// is decided here, so a new archive-file reader cannot be missed.
    pub const fn is_archive_file(self) -> bool {
        match self {
            EvidenceKind::RpmFile | EvidenceKind::IpkFile => true,
            // Spec 1970: a cached `.gem` or `.crate` is claimed, so it is no
            // `file` component; dropping its entry would leave the archive in
            // no component at all. It merges with the installed copy instead.
            EvidenceKind::CrateFile | EvidenceKind::GemFile => false,
            EvidenceKind::CargoAuditable
            | EvidenceKind::DynamicLinkage
            | EvidenceKind::ElfNotePackage
            | EvidenceKind::EmbeddedSourcePath
            | EvidenceKind::EmbeddedVersionString
            | EvidenceKind::JdkRuntimeCollapsed
            | EvidenceKind::PythonStdlibCollapsed
            | EvidenceKind::SymbolFingerprint
            | EvidenceKind::AlpmLocalDb
            | EvidenceKind::AppSrc
            | EvidenceKind::BrewCaskMetadata
            | EvidenceKind::BrewInstallReceipt
            | EvidenceKind::CabalFreeze
            | EvidenceKind::CabalPkgDescriptor
            | EvidenceKind::CocoapodsManifestLock
            | EvidenceKind::CocoapodsPodfileLock
            | EvidenceKind::CocoapodsPodfile
            | EvidenceKind::ComposerInstalledJson
            | EvidenceKind::ComposerJson
            | EvidenceKind::ComposerLock
            | EvidenceKind::HelmChartLock
            | EvidenceKind::HelmChartYaml
            | EvidenceKind::HelmTemplateImageRef
            | EvidenceKind::HpackManifest
            | EvidenceKind::MixExs
            | EvidenceKind::MixLock
            | EvidenceKind::NixFlakeLock
            | EvidenceKind::OpkgStatusDb
            | EvidenceKind::PubspecLock
            | EvidenceKind::PubspecYaml
            | EvidenceKind::RebarConfig
            | EvidenceKind::RebarLock
            | EvidenceKind::RpmdbSqlite
            | EvidenceKind::SbtBuild
            | EvidenceKind::SbtLock
            | EvidenceKind::StackYamlLock => false,
        }
    }
}

vocabulary! {
    /// The SBOM tier a component was resolved at (C5).
    SbomTier = "waybill:sbom-tier" {
        Analyzed => "analyzed",
        Build => "build",
        Declared => "declared",
        Deployed => "deployed",
        Design => "design",
        Image => "image",
        Source => "source",
    }
}

impl SbomTier {
    /// The CycloneDX `lifecycles[].phase` this tier contributes. `declared`
    /// and `image` contribute none.
    pub const fn cdx_phase(self) -> Option<&'static str> {
        match self {
            SbomTier::Build => Some("build"),
            SbomTier::Deployed => Some("operations"),
            SbomTier::Analyzed => Some("post-build"),
            SbomTier::Source => Some("pre-build"),
            SbomTier::Design => Some("design"),
            SbomTier::Declared | SbomTier::Image => None,
        }
    }

    /// The SPDX 3 `software_sbomType` value this tier contributes. `declared`
    /// and `image` contribute none.
    pub const fn spdx3_sbom_type(self) -> Option<&'static str> {
        match self {
            SbomTier::Design => Some("design"),
            SbomTier::Source => Some("source"),
            SbomTier::Build => Some("build"),
            SbomTier::Analyzed => Some("analyzed"),
            SbomTier::Deployed => Some("deployed"),
            SbomTier::Declared | SbomTier::Image => None,
        }
    }
}

vocabulary! {
    /// A binary file's format (C10).
    BinaryClass = "waybill:binary-class" {
        Elf => "elf",
        Macho => "macho",
        Pe => "pe",
        /// Spec 1682: GPU device code.
        LlvmBitcode => "llvm-bitcode",
        ClangOffloadBundle => "clang-offload-bundle",
        /// Spec 1683: a tar, zip or 7z file, or a compressed stream.
        Archive => "archive",
        /// Spec 1709: a static library.
        Ar => "ar",
    }
}

vocabulary! {
    /// How a binary links its dependencies (C12).
    LinkageKind = "waybill:linkage-kind" {
        Dynamic => "dynamic",
        Static => "static",
        Mixed => "mixed",
    }
}

vocabulary! {
    /// Why a Go binary's BuildInfo was not read (C13).
    BuildinfoStatus = "waybill:buildinfo-status" {
        /// A stripped binary: the BuildInfo magic is absent.
        Missing => "missing",
        /// Go before 1.18: the pre-inline format.
        Unsupported => "unsupported",
    }
}

vocabulary! {
    /// Whether a binary is packed (C15).
    BinaryPacked = "waybill:binary-packed" {
        Upx => "upx",
        NotPacked => "none",
    }
}

vocabulary! {
    /// How sure a binary reader is of a component's identity (C16).
    Confidence = "waybill:confidence" {
        Heuristic => "heuristic",
        High => "high",
    }
}

vocabulary! {
    /// Which reader and rule produced a component (C55). On the wire it is an
    /// annotation, not a field; see [`set_source_mechanism`].
    SourceMechanism = "waybill:source-mechanism" {
        // CMake and the C/C++ readers.
        BazelHttpArchive => "bazel-http-archive",
        /// A FetchContent population a build tree records (spec 1653).
        CmakeFetchcontent => "cmake-fetchcontent",
        CmakeFetchcontentGit => "cmake-fetchcontent-git",
        CmakeFetchcontentUrl => "cmake-fetchcontent-url",
        CmakeExternalproject => "cmake-externalproject",
        CmakeFileDownload => "cmake-file-download",
        CmakeFindPackage => "cmake-find-package",
        CmakePackageConfig => "cmake-package-config",
        CmakePackageVersion => "cmake-package-version",
        CmakePkgCheckModules => "cmake-pkg-check-modules",
        CmakeProject => "cmake-project",
        CmakeVendored => "cmake-vendored",
        ConanRecipe => "conan-recipe",
        GitSubmodule => "git-submodule",
        PkgConfig => "pkg-config",
        TherockManifest => "therock-manifest",
        TherockSysdeps => "therock-sysdeps",
        VcpkgManifest => "vcpkg-manifest",
        // Other readers.
        BitbakeRecipe => "bitbake-recipe",
        DotnetAssemblyMetadata => "dotnet-assembly-metadata",
        DotnetDepsJson => "dotnet-deps-json",
        HelmChartLock => "helm-chart-lock",
        HelmChartYaml => "helm-chart-yaml",
        HelmChartsTgz => "helm-charts-tgz",
        HelmTemplateImageRef => "helm-template-image-ref",
        IpkFile => "ipk-file",
        IpkFileArchiveExtraction => "ipk-file-archive-extraction",
        IpkFileFilenameFallback => "ipk-file-filename-fallback",
        MavenJarNested => "maven-jar-nested",
        OpkgInstalled => "opkg-installed",
        PipRequirementsTxt => "pip-requirements-txt",
        YoctoImageManifest => "yocto-image-manifest",
        YoctoLayerRoot => "yocto-layer-root",
    }
}

/// Set a component's source mechanism, the only way readers write it.
pub fn set_source_mechanism(annotations: &mut BTreeMap<String, serde_json::Value>, mechanism: SourceMechanism) {
    annotations.insert(
        SourceMechanism::KEY.to_string(),
        serde_json::Value::String(mechanism.as_str().to_string()),
    );
}

/// A component's source mechanism, for code that branches on it. `None` when
/// absent, or when the value is not a known string; a deserialised component
/// cannot hold such a value (see [`deserialize_annotations`]).
pub fn source_mechanism(annotations: &BTreeMap<String, serde_json::Value>) -> Option<SourceMechanism> {
    annotations.get(SourceMechanism::KEY)?.as_str()?.parse().ok()
}

/// Deserialise a component's annotation map, refusing a `waybill:` key the
/// catalog does not list with component scope, an internal key included
/// (spec 1955), and a source mechanism that is not a known string. A key
/// outside the `waybill:` namespace passes with its value (spec 1954
/// FR-011): a plugin's own keys are not waybill's business.
pub fn deserialize_annotations<'de, D>(deserializer: D) -> Result<BTreeMap<String, serde_json::Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use crate::types::annotation_keys::{key_kind, KeyKind, UnknownKey};
    use serde::Deserialize as _;
    let map = BTreeMap::<String, serde_json::Value>::deserialize(deserializer)?;
    for key in map.keys().filter(|k| k.starts_with("waybill:")) {
        match key_kind(key) {
            Some(KeyKind::Component) => {}
            kind => {
                return Err(serde::de::Error::custom(UnknownKey {
                    key: key.clone(),
                    internal: kind == Some(KeyKind::Internal),
                }))
            }
        }
    }
    if let Some(value) = map.get(SourceMechanism::KEY) {
        let text = value.as_str().ok_or_else(|| {
            serde::de::Error::custom(UnknownValue {
                vocabulary: SourceMechanism::KEY,
                value: value.to_string(),
                expected: SourceMechanism::TEXTS,
            })
        })?;
        text.parse::<SourceMechanism>().map_err(serde::de::Error::custom)?;
    }
    Ok(map)
}

/// Spec 1981, 1984, 1995 (#2126): the package-URL ecosystem of a reader
/// named in C105 `declarations-unread`. Gradle declares Maven coordinates and
/// pip declares pypi ones; every other reader is its own ecosystem. One table
/// for the document's producer and the corpus check that reads its output.
pub fn reader_ecosystem(reader: &str) -> &str {
    match reader {
        "gradle" => "maven",
        "pip" => "pypi",
        // Spec 2015: Deno's unnamed declarations are remote URLs and import
        // maps, which name no package type; remote modules are `generic`.
        "deno" => "generic",
        other => other,
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::str::FromStr;

    /// Spec 1995 (#2126): the readers whose ecosystem has another name.
    #[test]
    fn s1995_reader_ecosystems() {
        assert_eq!(reader_ecosystem("gradle"), "maven");
        assert_eq!(reader_ecosystem("pip"), "pypi");
        assert_eq!(reader_ecosystem("conan"), "conan");
        assert_eq!(reader_ecosystem("deno"), "generic");
    }

    /// Every value of `T` round-trips through its text, `Display` and serde,
    /// and no two values share a text.
    fn round_trips<T>()
    where
        T: Copy + PartialEq + core::fmt::Debug + core::fmt::Display + FromStr<Err = UnknownValue>,
        T: serde::Serialize + serde::de::DeserializeOwned,
        T: AllValues,
    {
        let mut seen = std::collections::BTreeSet::new();
        for &v in T::all() {
            let text = v.to_string();
            assert!(seen.insert(text.clone()), "{text} appears twice");
            assert_eq!(T::from_str(&text).unwrap(), v);
            let json = serde_json::to_string(&v).unwrap();
            assert_eq!(json, format!("\"{text}\""));
            assert_eq!(serde_json::from_str::<T>(&json).unwrap(), v);
        }
        assert_eq!(seen.len(), T::all().len());
    }

    /// Refusal: an unknown text names the key and the value, as `FromStr`
    /// and as serde.
    fn refuses<T>(key: &str)
    where
        T: core::fmt::Debug + FromStr<Err = UnknownValue> + serde::de::DeserializeOwned,
    {
        let err = T::from_str("waybill-fixture-unknown").unwrap_err();
        assert_eq!(err.vocabulary, key);
        assert_eq!(err.value, "waybill-fixture-unknown");
        let msg = serde_json::from_str::<T>("\"waybill-fixture-unknown\"").unwrap_err().to_string();
        assert!(msg.contains(key) && msg.contains("waybill-fixture-unknown"), "{msg}");
    }

    trait AllValues: Sized + 'static {
        fn all() -> &'static [Self];
    }
    macro_rules! all_values {
        ($($t:ty),+) => { $( impl AllValues for $t { fn all() -> &'static [Self] { <$t>::ALL } } )+ };
    }
    all_values!(EvidenceKind, SbomTier, BinaryClass, LinkageKind, BuildinfoStatus, BinaryPacked, Confidence, SourceMechanism);

    #[test]
    fn s1954_every_value_round_trips() {
        round_trips::<EvidenceKind>();
        round_trips::<SbomTier>();
        round_trips::<BinaryClass>();
        round_trips::<LinkageKind>();
        round_trips::<BuildinfoStatus>();
        round_trips::<BinaryPacked>();
        round_trips::<Confidence>();
        round_trips::<SourceMechanism>();
    }

    #[test]
    fn s1954_an_unknown_value_is_refused_naming_its_key() {
        refuses::<EvidenceKind>("waybill:evidence-kind");
        refuses::<SbomTier>("waybill:sbom-tier");
        refuses::<BinaryClass>("waybill:binary-class");
        refuses::<LinkageKind>("waybill:linkage-kind");
        refuses::<BuildinfoStatus>("waybill:buildinfo-status");
        refuses::<BinaryPacked>("waybill:binary-packed");
        refuses::<Confidence>("waybill:confidence");
        refuses::<SourceMechanism>("waybill:source-mechanism");
    }

    #[test]
    fn s1954_the_texts_are_the_vocabulary() {
        // 38 at spec 1954, then `gem-file` and `crate-file` (spec 1970).
        assert_eq!(EvidenceKind::ALL.len(), 40);
        assert_eq!(EvidenceKind::TEXTS.len(), EvidenceKind::ALL.len());
        assert!(!EvidenceKind::TEXTS.contains(&"rpmdb-bdb"), "research R6: nothing produces it");
        assert_eq!(SbomTier::TEXTS, &["analyzed", "build", "declared", "deployed", "design", "image", "source"]);
        assert_eq!(BinaryPacked::NotPacked.as_str(), "none");
    }

    /// Exactly the 8 binary kinds, as `BINARY_EVIDENCE_KINDS` listed them.
    #[test]
    fn s1954_the_binary_evidence_kinds() {
        let binary: Vec<&str> = EvidenceKind::ALL.iter().filter(|k| k.is_binary()).map(|k| k.as_str()).collect();
        assert_eq!(
            binary,
            [
                "cargo-auditable",
                "dynamic-linkage",
                "elf-note-package",
                "embedded-source-path",
                "embedded-version-string",
                "jdk-runtime-collapsed",
                "python-stdlib-collapsed",
                "symbol-fingerprint",
            ]
        );
    }

    /// The phases `tier_to_phase` and `tier_to_spdx3_sbomtype_value` gave at
    /// `7481bc27`, for every tier.
    #[test]
    fn s1954_each_tier_keeps_its_phases() {
        use SbomTier::*;
        let cdx: Vec<_> = SbomTier::ALL.iter().map(|t| (t.as_str(), t.cdx_phase())).collect();
        assert_eq!(
            cdx,
            [
                ("analyzed", Some("post-build")),
                ("build", Some("build")),
                ("declared", None),
                ("deployed", Some("operations")),
                ("design", Some("design")),
                ("image", None),
                ("source", Some("pre-build")),
            ]
        );
        for t in [Analyzed, Build, Deployed, Design, Source] {
            assert_eq!(t.spdx3_sbom_type(), Some(t.as_str()));
        }
        assert_eq!(Declared.spdx3_sbom_type(), None);
        assert_eq!(Image.spdx3_sbom_type(), None);
    }

    #[test]
    fn s1954_the_mechanism_accessors() {
        let mut map = BTreeMap::new();
        assert_eq!(source_mechanism(&map), None);
        set_source_mechanism(&mut map, SourceMechanism::PkgConfig);
        assert_eq!(map[SourceMechanism::KEY], serde_json::json!("pkg-config"));
        assert_eq!(source_mechanism(&map), Some(SourceMechanism::PkgConfig));
        map.insert(SourceMechanism::KEY.to_string(), serde_json::json!("waybill-fixture-unknown"));
        assert_eq!(source_mechanism(&map), None);
    }
}
