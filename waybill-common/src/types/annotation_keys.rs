//! Spec 1955 (#1835 item 2): every `waybill:` key a component's annotation
//! map may hold.
//!
//! `waybill:` is waybill's namespace. A key in it is either **catalogued**
//! (`docs/reference/sbom-format-mapping.md` lists it with component scope, and
//! every format emits it) or **internal** (a marker waybill's own passes read,
//! withheld from every document). Keys outside the namespace are not this
//! list's business: they pass through unchanged (spec 1954 FR-011).
//!
//! The list serves three readers: the emitters, which withhold internal keys;
//! deserialisation, which refuses any `waybill:` key that is not catalogued
//! (see [`crate::types::vocab::deserialize_annotations`]); and the audits in
//! `waybill-cli`, which hold it equal to the catalog and hold every key
//! production code writes to it.

/// What a `waybill:` component annotation key is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    /// Catalogued with component scope; emitted in every format.
    Component,
    /// Read by waybill's own passes; never emitted, never deserialised.
    Internal,
}

use KeyKind::{Component, Internal};

/// Every `waybill:` component annotation key, sorted by key.
pub const COMPONENT_KEYS: &[(&str, KeyKind)] = &[
    ("waybill:also-detected-via", Component),
    ("waybill:arch-source", Component),
    ("waybill:assembly-cultures", Component),
    ("waybill:assembly-version-file", Component),
    ("waybill:assembly-version-informational", Component),
    ("waybill:assembly-version-informational-stripped", Component),
    ("waybill:assembly-version-runtime", Component),
    ("waybill:assertion-conflict", Component),
    ("waybill:bazel-archive-name", Component),
    ("waybill:bbappend-applied", Component),
    ("waybill:binary-class", Component),
    ("waybill:binary-packed", Component),
    ("waybill:binary-stripped", Component),
    ("waybill:boot-library-compiler", Component),
    ("waybill:boot-library-dependencies", Component),
    ("waybill:build-inclusion", Component),
    ("waybill:build-inclusion-derivation", Component),
    ("waybill:build-reference", Component),
    ("waybill:buildinfo-status", Component),
    ("waybill:built-in-requirement", Component),
    ("waybill:bundled-candidate", Component),
    ("waybill:bundled-tree-directory", Component),
    ("waybill:cabal-build-tool-executable", Component),
    ("waybill:cache-freshness", Component),
    ("waybill:cargo-activation-evidence", Component),
    ("waybill:cargo-auditable-kind", Component),
    ("waybill:cargo-auditable-source", Component),
    ("waybill:cargo-dependency-kinds", Internal),
    ("waybill:cargo-metadata-facts", Internal),
    ("waybill:cargo-proc-macro", Internal),
    ("waybill:cargo-vcs-source-url", Component),
    ("waybill:closure-admission", Component),
    ("waybill:closure-binary-identity", Component),
    ("waybill:closure-contents", Component),
    ("waybill:closure-ecosystem-identity", Component),
    ("waybill:closure-identity", Component),
    ("waybill:closure-member-role", Component),
    ("waybill:closure-patches", Component),
    ("waybill:closure-role", Component),
    ("waybill:closure-unclassified-refs", Component),
    ("waybill:cmake-build-reach", Component),
    ("waybill:cmake-build-settlement", Component),
    ("waybill:cmake-fetch-conditions", Component),
    ("waybill:cmake-fetch-wrapper", Component),
    ("waybill:cmake-find-conditions", Component),
    ("waybill:cmake-find-package-name", Component),
    ("waybill:cmake-link-conditions", Component),
    ("waybill:cmake-version-included-by", Component),
    ("waybill:co-owned-by", Component),
    ("waybill:compiled-source-dirs", Internal),
    ("waybill:component-kind", Component),
    ("waybill:component-role", Component),
    ("waybill:component-tier", Component),
    ("waybill:composer-type", Component),
    ("waybill:confidence", Component),
    ("waybill:copyright", Component),
    ("waybill:cpe-candidates", Component),
    ("waybill:cpe-provenance", Component),
    ("waybill:cross-ecosystem-inference", Component),
    ("waybill:cross-ecosystem-inference-ambiguous", Component),
    ("waybill:crypto-asset", Component),
    ("waybill:crypto-evidence", Component),
    ("waybill:declared-as", Component),
    ("waybill:declared-hashes", Component),
    ("waybill:declared-version", Component),
    ("waybill:declared-version-expression", Component),
    ("waybill:demoted-from-main-module", Component),
    ("waybill:dep-alternative-alternates", Component),
    ("waybill:dependencies-unread", Internal),
    ("waybill:depends-alternatives", Internal),
    ("waybill:depends-pending", Internal),
    ("waybill:depends-unresolved", Component),
    ("waybill:deployable-artifact", Internal),
    ("waybill:deps-dev-match", Component),
    ("waybill:deps-dev-outcome", Component),
    ("waybill:description", Component),
    ("waybill:detected-cargo-auditable", Component),
    ("waybill:detected-go", Component),
    ("waybill:device-code", Component),
    ("waybill:direct-url-source", Component),
    ("waybill:dotnet-runtime-target", Component),
    ("waybill:download-url", Component),
    ("waybill:duplicate-purl-divergent", Component),
    ("waybill:elf-build-id", Component),
    ("waybill:elf-compiler-stamps", Component),
    ("waybill:elf-debuglink", Component),
    ("waybill:elf-runpath", Component),
    ("waybill:elixir-extraction-mode", Component),
    ("waybill:embedded-device-code", Component),
    ("waybill:embedded-path-binaries", Component),
    ("waybill:erlang-app-dep-kind", Component),
    ("waybill:evidence-kind", Component),
    ("waybill:file-paths", Component),
    ("waybill:file-paths-truncated", Component),
    ("waybill:fingerprint-also-matched", Component),
    ("waybill:fingerprint-confidence", Component),
    ("waybill:fingerprint-corpus-sha", Component),
    ("waybill:fingerprint-symbols-matched", Component),
    ("waybill:gem-platforms", Component),
    ("waybill:ghc-stdlib", Component),
    ("waybill:go-indirect-require", Internal),
    ("waybill:go-transitive-source", Component),
    ("waybill:go-transitive-unresolved-reason", Component),
    ("waybill:go-vcs-modified", Component),
    ("waybill:go-vcs-revision", Component),
    ("waybill:go-vcs-time", Component),
    ("waybill:gradle-configurations", Component),
    ("waybill:gradle-platform-import", Component),
    ("waybill:gradle-subproject-tier", Component),
    ("waybill:haskell-version-unresolved-reason", Component),
    ("waybill:helm-lock-authoritative", Component),
    ("waybill:host-cache-facts", Component),
    ("waybill:identity-source", Component),
    ("waybill:image-name", Component),
    ("waybill:image-presence", Component),
    ("waybill:image-ref-raw", Component),
    ("waybill:image-ref-unresolved", Component),
    ("waybill:imported-by", Component),
    ("waybill:in-umbrella", Component),
    ("waybill:interpreted-code", Internal),
    ("waybill:ipk-file-list", Component),
    ("waybill:is-cargo-workspace-toplevel", Internal),
    ("waybill:is-workspace-root", Internal),
    ("waybill:kmp-source-set", Component),
    ("waybill:layer-digest", Component),
    ("waybill:layer-name", Component),
    ("waybill:licence-disagreement", Component),
    ("waybill:licence-files", Component),
    ("waybill:licence-sources", Internal),
    ("waybill:license-concluded-source", Component),
    ("waybill:license-source", Component),
    ("waybill:license-text-sha256", Component),
    ("waybill:lifecycle-scope", Component),
    ("waybill:lifecycle-scope-derivation", Component),
    ("waybill:linkage-kind", Component),
    ("waybill:lockfile-orphan", Component),
    ("waybill:macho-build-tools", Component),
    ("waybill:macho-build-version", Component),
    ("waybill:macho-codesign-flags", Component),
    ("waybill:macho-codesign-identifier", Component),
    ("waybill:macho-codesign-team-id", Component),
    ("waybill:macho-min-os", Component),
    ("waybill:macho-rpath", Component),
    ("waybill:macho-uuid", Component),
    ("waybill:management-source", Component),
    ("waybill:manifest-authors", Internal),
    ("waybill:manifest-dir", Internal),
    ("waybill:marker-excluded-deps", Component),
    ("waybill:marker-gated-depends", Internal),
    ("waybill:membership-source", Component),
    ("waybill:names-files", Internal),
    ("waybill:nested-licenses", Internal),
    ("waybill:nix-backport-identity", Internal),
    ("waybill:nix-curated-cpe", Internal),
    ("waybill:nix-eval-origin", Component),
    ("waybill:nix-eval-superseded-version", Component),
    ("waybill:nix-evaluated-package", Internal),
    ("waybill:nix-lock-referenced", Internal),
    ("waybill:nix-nar-hash", Component),
    ("waybill:nix-original-pin-state", Component),
    ("waybill:nix-original-ref", Component),
    ("waybill:nix-root-input", Internal),
    ("waybill:nixpkgs-candidate-compilers", Component),
    ("waybill:nixpkgs-component-origin", Component),
    ("waybill:nixpkgs-declaration", Component),
    ("waybill:nixpkgs-resolved-via", Component),
    ("waybill:nixpkgs-version-disagreement", Component),
    ("waybill:not-linked", Component),
    ("waybill:npm-role", Component),
    ("waybill:operator-cpe", Internal),
    ("waybill:opkg-status-fallback", Component),
    ("waybill:optional-derivation", Component),
    ("waybill:orphan-reason", Component),
    ("waybill:otp-stdlib", Component),
    ("waybill:package-provides", Internal),
    ("waybill:package-shape", Component),
    ("waybill:pants-resolve", Component),
    ("waybill:pants-resolve-namespace", Component),
    ("waybill:pants-target", Component),
    ("waybill:path", Component),
    ("waybill:pe-linker-version", Component),
    ("waybill:pe-machine", Component),
    ("waybill:pe-pdb-id", Component),
    ("waybill:pe-subsystem", Component),
    ("waybill:peer-edge-targets", Component),
    ("waybill:pkg-config-name", Component),
    ("waybill:pkg-config-private-requires", Component),
    ("waybill:pnpm-alias", Component),
    ("waybill:produces-binaries", Component),
    ("waybill:pypi-artifact-url", Internal),
    ("waybill:pypi-source-url", Component),
    ("waybill:python-lockfile-format", Component),
    ("waybill:python-req-file-scope", Component),
    ("waybill:raw-version", Component),
    ("waybill:rdepends-unresolved", Component),
    ("waybill:read-set-source", Component),
    ("waybill:record-declared-name", Component),
    ("waybill:requirement-ranges", Component),
    ("waybill:requirement-unsatisfied", Component),
    ("waybill:requires-python", Component),
    ("waybill:resolve-classification-source", Component),
    ("waybill:resolver-step", Component),
    ("waybill:resolver-tier", Component),
    ("waybill:retiered-from", Component),
    ("waybill:root-in-submodule", Internal),
    ("waybill:root-uncontained-losses", Internal),
    ("waybill:sbom-tier", Component),
    ("waybill:scala-version-source", Component),
    ("waybill:scanner-discovered-copyright", Component),
    ("waybill:scanner-discovered-description", Component),
    ("waybill:scanner-discovered-licenses", Component),
    ("waybill:scanner-discovered-name", Component),
    ("waybill:scanner-discovered-supplier", Component),
    ("waybill:scope-classification-source", Component),
    ("waybill:sdk-name", Component),
    ("waybill:service-endpoints", Component),
    ("waybill:shade-relocation", Component),
    ("waybill:soname-resolution", Component),
    ("waybill:source-connection-ids", Component),
    ("waybill:source-document-binding", Component),
    ("waybill:source-file", Component),
    ("waybill:source-files", Component),
    ("waybill:source-files-nested-url", Component),
    ("waybill:source-manifests", Component),
    ("waybill:source-mechanism", Component),
    ("waybill:source-package", Component),
    ("waybill:source-read-set", Component),
    ("waybill:source-revision", Component),
    ("waybill:source-tier", Component),
    ("waybill:source-type", Component),
    ("waybill:source-url", Component),
    ("waybill:src-uri", Component),
    ("waybill:src-uri-local-only", Component),
    ("waybill:srcrev", Component),
    ("waybill:srcrev-by-machine", Component),
    ("waybill:stackage-resolver", Component),
    ("waybill:subspec", Component),
    ("waybill:superseded-declarations", Component),
    ("waybill:supplement-licenses", Component),
    ("waybill:symbol-evidence", Internal),
    ("waybill:synthesized-from", Component),
    ("waybill:synthetic-built-in", Component),
    ("waybill:test-runner-evidence", Internal),
    ("waybill:therock-release", Component),
    ("waybill:therock-release-root", Internal),
    ("waybill:therock-source-vcs", Internal),
    ("waybill:therock-submodule", Component),
    ("waybill:trace-attach-late", Component),
    ("waybill:umbrella-root", Component),
    ("waybill:unresolved-declared-dep", Component),
    ("waybill:unresolved-reason", Component),
    ("waybill:vcpkg-port-version", Component),
    ("waybill:vcs-declared-ref", Component),
    ("waybill:vcs-ref", Component),
    ("waybill:vendored", Component),
    ("waybill:vendored-signals", Component),
    ("waybill:vendoring-project", Internal),
    ("waybill:version-absence", Component),
    ("waybill:version-constraint", Component),
    ("waybill:version-derivation", Component),
    ("waybill:version-range", Component),
    ("waybill:version-status", Component),
    ("waybill:workspace-member", Component),
    ("waybill:yarn-alias", Component),
    ("waybill:yocto-class-extend", Component),
    ("waybill:yocto-description", Component),
    ("waybill:yocto-layer", Component),
    ("waybill:yocto-layer-series", Component),
    ("waybill:yocto-layer-version", Component),
    ("waybill:yocto-layer-version-missing", Component),
    ("waybill:yocto-license-closed", Component),
    ("waybill:yocto-overrides-merged", Component),
    ("waybill:yocto-recipe-name", Component),
    ("waybill:yocto-recipe-version", Component),
    ("waybill:yocto-unexpanded-vars", Component),
];

/// The kind of `key`, or `None` when it is not on the list.
pub fn key_kind(key: &str) -> Option<KeyKind> {
    COMPONENT_KEYS
        .binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| COMPONENT_KEYS[i].1)
}

/// Annotation keys that drive internal selection logic and MUST NOT
/// appear in serialized SBOM output. Filtered at every per-format
/// `extra_annotations` iteration site (CDX builder, SPDX 2.3 + 3
/// annotations). Spec 1955: they are the keys the component key list
/// (`waybill_common::types::annotation_keys`) marks internal, the same list
/// that refuses them at deserialisation; each module that writes one keeps
/// its own constant, and a test holds the constants to the list.
/// Spec 2025: moved from `waybill-sbom/src/generate/root_selector.rs`.
pub fn is_internal_emission_key(key: &str) -> bool {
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
/// Spec 2025: moved from `waybill-sbom/src/generate/root_selector.rs`.
pub fn is_field_owned_annotation_key(key: &str) -> bool {
    matches!(key, "waybill:source-files")
}

/// A `waybill:` key a deserialised component may not carry.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{} annotation key `{key}`: the waybill: namespace holds only the keys `docs/reference/sbom-format-mapping.md` lists with component scope", if *internal { "internal" } else { "unknown" })]
pub struct UnknownKey {
    /// The key.
    pub key: String,
    /// True when the key is on the list as [`KeyKind::Internal`].
    pub internal: bool,
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1955_the_list_is_sorted_without_duplicates() {
        for pair in COMPONENT_KEYS.windows(2) {
            assert!(pair[0].0 < pair[1].0, "{} is not before {}", pair[0].0, pair[1].0);
        }
    }

    #[test]
    fn s1955_every_key_is_in_the_waybill_namespace() {
        for (key, _) in COMPONENT_KEYS {
            let name = key.strip_prefix("waybill:").unwrap_or_else(|| panic!("{key} is not a waybill: key"));
            assert!(
                !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
                "{key} is not a plain lowercase key"
            );
        }
    }

    #[test]
    fn s1955_key_kind_finds_each_kind() {
        assert_eq!(key_kind("waybill:source-mechanism"), Some(KeyKind::Component));
        assert_eq!(key_kind("waybill:is-workspace-root"), Some(KeyKind::Internal));
        assert_eq!(key_kind("waybill:waybill-fixture-unknown"), None);
        assert_eq!(key_kind("acme_corp_owner"), None);
        for (key, kind) in COMPONENT_KEYS {
            assert_eq!(key_kind(key), Some(*kind), "{key}");
        }
    }
}
