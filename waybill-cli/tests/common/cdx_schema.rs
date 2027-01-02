//! Shared CycloneDX 1.6 schema validator for integration tests.
//!
//! Milestone 777 (FR-008) extracted this from the duplicated copies in
//! `sbom_user_metadata.rs` and `sbom_type_signaling.rs` so the signing
//! tests validate against the same schema rather than a third copy.
//!
//! # Why the JSF reference is NOT stubbed
//!
//! The CDX 1.6 schema reaches two external schemas by relative `$ref`:
//! `spdx.schema.json` (license-expression strings) and
//! `jsf-0.82.schema.json` (`#/definitions/signature`).
//!
//! Both were previously replaced with permissive stubs, on the premise
//! that waybill never emits signed BOMs. That premise was false —
//! `--sign-key` has emitted signed BOMs since milestone 221 — and the
//! `{}` stub meant *any* signature object validated. That is precisely
//! how the malformed `publicKey` this milestone fixes went unnoticed:
//! the placement defect lives in the CDX schema itself and would have
//! been caught, but the key-shape defect sits behind the stubbed `$ref`
//! and was invisible.
//!
//! The JSF schema is therefore vendored and served for real.
//!
//! # Why the SPDX license list is not stubbed either
//!
//! `spdx.schema.json` is the enumeration `license.id` must be in, and each
//! CycloneDX version ships its own. It was a `{"type": "string"}` stub on
//! the premise that the real list accepts every identifier waybill emits.
//! That premise was false too: CycloneDX 1.6's list lacks 69 of the SPDX
//! License List 3.27.0 identifiers waybill knows, and the stub let
//! `image-postgres16`'s golden, with `license.id` `SMAIL-GPL`, pass every
//! suite (#1928, spec 1968). Each validator is now given its own version's
//! list, the same files the CycloneDX writer gates on
//! (`waybill-sbom/src/generate/cyclonedx/spdx-<version>.schema.json`).

use std::path::PathBuf;
use std::sync::OnceLock;

// `waybill-sbom`'s unit tests include this file too (spec 2025 phase 4h), so
// paths start at the workspace root, not at the including crate.
fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

pub fn cdx_schema_path() -> PathBuf {
    workspace().join("waybill-cli/tests/fixtures/schemas/cyclonedx-1.6.json")
}

/// Spec 1708: the vendored CycloneDX 1.7 schema (`specs/1708-cyclonedx-1-7/
/// measurements/schemas.md` records its source and checksum).
pub fn cdx17_schema_path() -> PathBuf {
    workspace().join("waybill-cli/tests/fixtures/schemas/cyclonedx-1.7.json")
}

pub fn cryptography_defs_schema_path() -> PathBuf {
    workspace().join("waybill-cli/tests/fixtures/schemas/cryptography-defs.schema.json")
}

pub fn jsf_schema_path() -> PathBuf {
    workspace().join("waybill-cli/tests/fixtures/schemas/jsf-0.82.schema.json")
}

/// Spec 1968: a CycloneDX version's own `spdx.schema.json`, the list its
/// `license.id` enumeration takes. One copy, shared with the writer.
pub fn spdx_list_schema_path(version: &str) -> PathBuf {
    workspace().join(format!("waybill-sbom/src/generate/cyclonedx/spdx-{version}.schema.json"))
}

/// Resolves a CycloneDX schema's external references.
///
/// `jsf-0.82.schema.json` and `cryptography-defs.schema.json` resolve to
/// the vendored upstream documents. `spdx.schema.json` resolves to the list
/// of the version this retriever was built for (spec 1968): both versions
/// reference it by the same relative name, so one retriever cannot serve
/// both.
pub struct CdxRefRetriever {
    /// `"1.6"` or `"1.7"`.
    pub version: &'static str,
}

impl jsonschema::Retrieve for CdxRefRetriever {
    fn retrieve(
        &self,
        uri: &jsonschema::Uri<String>,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>> {
        let s = uri.as_str();
        if s.ends_with("spdx.schema.json") {
            let raw = std::fs::read_to_string(spdx_list_schema_path(self.version))?;
            return Ok(serde_json::from_str(&raw)?);
        }
        if s.ends_with("jsf-0.82.schema.json") {
            let raw = std::fs::read_to_string(jsf_schema_path())?;
            return Ok(serde_json::from_str(&raw)?);
        }
        // Spec 1708: CycloneDX 1.7 also references this one.
        if s.ends_with("cryptography-defs.schema.json") {
            let raw = std::fs::read_to_string(cryptography_defs_schema_path())?;
            return Ok(serde_json::from_str(&raw)?);
        }
        Err(format!("unexpected external schema reference: {s}").into())
    }
}

/// CDX 1.6 validator with its external references resolved.
///
/// `should_validate_formats(true)` is set explicitly even though it is
/// already the default: `jsonschema` resolves that default by draft
/// (on for draft-04/06/07, off for 2020-12), and both schemas here are
/// draft-07. Stating it means a future schema-draft bump cannot
/// silently disable format assertion. It matters for signatures — JSF
/// types `signature.algorithm` as `oneOf[uri-format string, enum]`, and
/// without format assertion a valid `"ES256"` matches both branches and
/// fails `oneOf`.
pub fn cdx_validator() -> &'static jsonschema::Validator {
    static CELL: OnceLock<jsonschema::Validator> = OnceLock::new();
    CELL.get_or_init(|| {
        let raw = std::fs::read_to_string(cdx_schema_path()).expect("read CDX 1.6 schema");
        let schema: serde_json::Value = serde_json::from_str(&raw).expect("parse CDX schema");
        jsonschema::options()
            .with_retriever(CdxRefRetriever { version: "1.6" })
            .should_validate_formats(true)
            .build(&schema)
            .expect("compile CDX 1.6 schema")
    })
}

/// Validate a CDX document, returning every error as a printable list.
/// Empty vec == valid.
pub fn cdx_validation_errors(doc: &serde_json::Value) -> Vec<String> {
    cdx_validator()
        .iter_errors(doc)
        .map(|e| format!("{}: {e}", e.instance_path()))
        .collect()
}

/// Spec 1708: the CycloneDX 1.7 validator, with the same reference handling
/// as 1.6 plus `cryptography-defs.schema.json`. The 1.7 schema types
/// `specVersion` as any string, so callers assert its value themselves.
pub fn cdx17_validator() -> &'static jsonschema::Validator {
    static CELL: OnceLock<jsonschema::Validator> = OnceLock::new();
    CELL.get_or_init(|| {
        let raw = std::fs::read_to_string(cdx17_schema_path()).expect("read CDX 1.7 schema");
        let schema: serde_json::Value = serde_json::from_str(&raw).expect("parse CDX 1.7 schema");
        jsonschema::options()
            .with_retriever(CdxRefRetriever { version: "1.7" })
            .should_validate_formats(true)
            .build(&schema)
            .expect("compile CDX 1.7 schema")
    })
}

/// Every CycloneDX 1.7 validation error, as a printable list. Empty == valid.
pub fn cdx17_validation_errors(doc: &serde_json::Value) -> Vec<String> {
    cdx17_validator()
        .iter_errors(doc)
        .map(|e| format!("{}: {e}", e.instance_path()))
        .collect()
}
