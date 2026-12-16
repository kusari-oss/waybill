//! Spec 1491 (#1491) — an operator's `--cpe-map` file: TOML rows keyed by
//! versionless PURL, each with NVD vendor and product pairs, the evidence
//! fields optional. Contract: `specs/1491-operator-cpe-table/data-model.md`.
//!
//! The curated pairs it overrides are the identity corpus's `cpe/` (spec
//! 1967, `scan_fs::binary::identity::cpe`), which applies the same pair
//! rules ([`check_pair`]).

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;
use waybill_common::types::purl::Purl;

/// An operator's table.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CpeTable {
    #[serde(default)]
    pub(crate) row: Vec<CpeRow>,
}

/// A versionless PURL and the NVD `(vendor, product)` pairs it maps to. The
/// first pair is the primary CPE.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CpeRow {
    pub(crate) key: String,
    pub(crate) pair: Vec<CpePair>,
}

/// One `(vendor, product)` and, optionally, the dictionary evidence for it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CpePair {
    pub(crate) vendor: String,
    pub(crate) product: String,
    pub(crate) dictionary_entries: Option<u32>,
    pub(crate) observed: Option<String>,
    /// Accepted, so an operator's file may record where a pair's evidence
    /// is, as the corpus's rows do; never read.
    #[allow(dead_code)]
    pub(crate) dictionary_evidence: Option<String>,
    #[allow(dead_code)]
    pub(crate) title_evidence: Option<String>,
}

/// Where a table came from, for error messages.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Origin<'a> {
    /// `--cpe-map <path>`.
    Operator(&'a Path),
}

impl std::fmt::Display for Origin<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Operator(path) => write!(f, "--cpe-map {}", path.display()),
        }
    }
}

/// Why a table was rejected. Each names the table and, for a row, its
/// position and key, so the operator can find it (contracts/cli.md).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub(crate) enum CpeTableError {
    #[error("{origin}: not a valid CPE table: {message}")]
    Syntax { origin: String, message: String },
    #[error("{origin}: row {index} ({key}): {reason}")]
    Row { origin: String, index: usize, key: String, reason: String },
}

/// Parse and validate a table (data-model.md § Validation failures).
pub(crate) fn parse(text: &str, origin: Origin<'_>) -> Result<CpeTable, CpeTableError> {
    let table: CpeTable = toml::from_str(text).map_err(|e| CpeTableError::Syntax {
        origin: origin.to_string(),
        message: e.message().to_string(),
    })?;
    if table.row.is_empty() {
        return Err(CpeTableError::Syntax {
            origin: origin.to_string(),
            message: "the table has no rows".to_string(),
        });
    }
    let mut seen = HashSet::new();
    for (i, row) in table.row.iter().enumerate() {
        let fail = |reason: String| CpeTableError::Row {
            origin: origin.to_string(),
            index: i + 1,
            key: row.key.clone(),
            reason,
        };
        parse_key(&row.key).map_err(fail)?;
        if !seen.insert(row.key.as_str()) {
            return Err(fail("the key appears more than once".to_string()));
        }
        if row.pair.is_empty() {
            return Err(fail("the row has no vendor/product pair".to_string()));
        }
        for pair in &row.pair {
            validate_pair(pair).map_err(fail)?;
        }
    }
    Ok(table)
}

/// A key is a versionless PURL: no version, qualifiers or subpath.
fn parse_key(raw: &str) -> Result<Purl, String> {
    if raw.contains('?') || raw.contains('#') {
        return Err("the key must be a PURL without qualifiers or subpath".to_string());
    }
    let purl = Purl::new(raw).map_err(|e| format!("the key is not a PURL: {e}"))?;
    if purl.version().is_some() {
        return Err(
            "the key must be a versionless PURL; the CPE takes the component's version"
                .to_string(),
        );
    }
    Ok(purl)
}

fn validate_pair(pair: &CpePair) -> Result<(), String> {
    check_pair(&pair.vendor, &pair.product, pair.dictionary_entries, pair.observed.as_deref())
}

/// The rules every `(vendor, product)` pair meets, wherever it comes from:
/// an operator's `--cpe-map`, or the identity corpus's `cpe/` (spec 1967).
pub(crate) fn check_pair(vendor: &str, product: &str, dictionary_entries: Option<u32>, observed: Option<&str>) -> Result<(), String> {
    let who = format!("{vendor}:{product}");
    for (field, value) in [("vendor", vendor), ("product", product)] {
        if value.is_empty() {
            return Err(format!("{who}: the {field} is empty"));
        }
        if value.contains('*') || value.contains('?') {
            return Err(format!("{who}: the {field} is a wildcard; name the {field}"));
        }
    }
    if crate::generate::cpe::format_cpe(vendor, product, "1.0").is_none() {
        return Err(format!("{who}: does not form a valid CPE 2.3 name"));
    }
    if dictionary_entries == Some(0) {
        return Err(format!("{who}: dictionary_entries is 0, so NVD does not have the pair"));
    }
    if let Some(date) = observed {
        if !is_iso_date(date) {
            return Err(format!("{who}: observed {date:?} is not YYYY-MM-DD"));
        }
    }
    Ok(())
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn operator(text: &str) -> Result<CpeTable, CpeTableError> {
        parse(text, Origin::Operator(Path::new("map.toml")))
    }

    fn reason(r: Result<CpeTable, CpeTableError>) -> String {
        match r {
            Err(e) => e.to_string(),
            Ok(t) => panic!("expected a rejection, parsed {} rows", t.row.len()),
        }
    }

    /// T003 — valid tables parse; an operator row needs no evidence.
    #[test]
    fn valid_tables_parse() {
        let with_evidence = operator(
            "[[row]]\nkey = \"pkg:generic/zlib\"\npair = [ { vendor = \"zlib\", product = \"zlib\", \
             dictionary_entries = 1, observed = \"2026-11-13\", dictionary_evidence = \"d\", title_evidence = \"t\" } ]\n",
        )
        .unwrap();
        assert_eq!(with_evidence.row.len(), 1);

        let op = operator(
            "[[row]]\nkey = \"pkg:deb/debian/waybill-fixture-lib\"\n\
             pair = [ { vendor = \"waybill-fixture-vendor\", product = \"waybill-fixture-lib\" } ]\n",
        )
        .unwrap();
        assert_eq!(op.row[0].pair[0].dictionary_entries, None);
    }

    /// T003 — each rejection in data-model § Validation failures names the
    /// row and says why.
    #[test]
    fn each_malformed_table_is_rejected_with_the_row_named() {
        let pair = r#"{ vendor = "v", product = "p" }"#;
        let row = |key: &str| format!("[[row]]\nkey = \"{key}\"\npair = [ {pair} ]\n");

        assert!(reason(operator("not toml [")).contains("not a valid CPE table"));
        assert!(reason(operator("")).contains("no rows"));
        assert!(reason(operator(&format!(
            "[[row]]\nkey = \"pkg:generic/x\"\nextra = 1\npair = [ {pair} ]\n"
        )))
        .contains("not a valid CPE table"));
        assert!(reason(operator(&format!("{}{}", row("pkg:generic/x"), row("pkg:generic/x"))))
            .contains("row 2 (pkg:generic/x): the key appears more than once"));
        assert!(reason(operator(&row("pkg:generic/x@1.0"))).contains("versionless"));
        assert!(reason(operator(&row("pkg:generic/x?arch=amd64"))).contains("qualifiers"));
        assert!(reason(operator(&row("not-a-purl"))).contains("not a PURL"));
        assert!(reason(operator(
            "[[row]]\nkey = \"pkg:generic/x\"\npair = [ { vendor = \"*\", product = \"p\" } ]\n"
        ))
        .contains("wildcard"));
        assert!(reason(operator(
            "[[row]]\nkey = \"pkg:generic/x\"\npair = [ { vendor = \"v\", product = \"\" } ]\n"
        ))
        .contains("product is empty"));
        assert!(reason(operator("[[row]]\nkey = \"pkg:generic/x\"\npair = []\n"))
            .contains("no vendor/product pair"));
        assert!(reason(operator(
            "[[row]]\nkey = \"pkg:generic/x\"\npair = [ { vendor = \"v\", product = \"p\", dictionary_entries = 0 } ]\n"
        ))
        .contains("dictionary_entries is 0"));
        assert!(reason(operator(
            "[[row]]\nkey = \"pkg:generic/x\"\npair = [ { vendor = \"v\", product = \"p\", observed = \"13 Nov\" } ]\n"
        ))
        .contains("not YYYY-MM-DD"));
    }
}
