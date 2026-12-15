//! Spec 1961 (#1810): cryptographic assets, carried beside the components.
//!
//! A cryptographic asset (an algorithm or a protocol in this spec) has no
//! package URL. Its identity is its own, in the form CycloneDX's CBOM
//! examples use: `crypto/<asset_type>/<name>[@<oid>]`. It is not a
//! `ResolvedComponent`, so no pass keyed on package URLs ever sees one
//! (research R6).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// What kind of cryptographic asset. CycloneDX's `assetType` also has
/// `certificate` and `related-crypto-material`; they come with the spec
/// that inventories certificate and key files (clarification 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetType {
    Algorithm,
    Protocol,
}

impl AssetType {
    pub const ALL: [AssetType; 2] = [AssetType::Algorithm, AssetType::Protocol];

    pub fn as_str(self) -> &'static str {
        match self {
            AssetType::Algorithm => "algorithm",
            AssetType::Protocol => "protocol",
        }
    }

    pub fn parse(text: &str) -> Option<AssetType> {
        AssetType::ALL.into_iter().find(|t| t.as_str() == text)
    }
}

/// What an occurrence established, on an ordered ladder (clarification 3):
/// a package imported < a package linked into a binary (Go's linker drops
/// unreachable code) < an algorithm used. Later levels go above these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EvidenceLevel {
    Imported,
    Linked,
    Used,
}

impl EvidenceLevel {
    pub const ALL: [EvidenceLevel; 3] = [EvidenceLevel::Imported, EvidenceLevel::Linked, EvidenceLevel::Used];

    pub fn as_str(self) -> &'static str {
        match self {
            EvidenceLevel::Imported => "imported",
            EvidenceLevel::Linked => "linked",
            EvidenceLevel::Used => "used",
        }
    }

    pub fn parse(text: &str) -> Option<EvidenceLevel> {
        EvidenceLevel::ALL.into_iter().find(|l| l.as_str() == text)
    }
}

/// One place an asset was seen.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Occurrence {
    /// The source file or binary, relative to the scan root.
    pub path: String,
    /// What was found there: a Go package path, for example.
    pub symbol: String,
    pub level: EvidenceLevel,
    /// Seen only from test code (a `_test.go` import).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub test_only: bool,
}

/// A cryptographic asset: one per algorithm or protocol across the scan
/// (clarification 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CryptoAsset {
    pub id: String,
    pub asset_type: AssetType,
    pub name: String,
    /// CycloneDX `cryptoProperties`, in 1.7's field set.
    pub crypto_properties: serde_json::Value,
    pub occurrences: Vec<Occurrence>,
    /// Package URLs of the components that provide it.
    pub providers: Vec<String>,
}

/// The id's name part: lowercased, anything but `[a-z0-9.-]` made `-`, so
/// `SHA-512/256` is `sha-512-256` and never a path separator.
fn id_name(name: &str) -> String {
    name.to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '-' })
        .collect()
}

impl CryptoAsset {
    /// The deterministic identity of an asset.
    pub fn identity(asset_type: AssetType, name: &str, oid: Option<&str>) -> String {
        match oid {
            Some(oid) => format!("crypto/{}/{}@{oid}", asset_type.as_str(), id_name(name)),
            None => format!("crypto/{}/{}", asset_type.as_str(), id_name(name)),
        }
    }

    /// The strongest level of its occurrences.
    pub fn strongest(&self) -> Option<EvidenceLevel> {
        self.occurrences.iter().map(|o| o.level).max()
    }

    /// Seen only from test code.
    pub fn test_only(&self) -> bool {
        !self.occurrences.is_empty() && self.occurrences.iter().all(|o| o.test_only)
    }

    /// Adds `other`'s occurrences and providers. Name and properties are
    /// this asset's: the first finding in entry order wins (spec 1960).
    /// An occurrence at the same (path, symbol) keeps the stronger level,
    /// and is test-only only if both are.
    pub fn merge(&mut self, other: CryptoAsset) {
        let mut by_place: BTreeMap<(String, String), Occurrence> = BTreeMap::new();
        for o in self.occurrences.drain(..).chain(other.occurrences) {
            match by_place.get_mut(&(o.path.clone(), o.symbol.clone())) {
                Some(have) => {
                    have.level = have.level.max(o.level);
                    have.test_only = have.test_only && o.test_only;
                }
                None => {
                    by_place.insert((o.path.clone(), o.symbol.clone()), o);
                }
            }
        }
        self.occurrences = by_place.into_values().collect();
        self.providers.extend(other.providers);
        self.providers.sort();
        self.providers.dedup();
    }

    /// Assets merged by identity, in order of first appearance kept for the
    /// winner of each id, then sorted by id.
    pub fn merge_all(assets: impl IntoIterator<Item = CryptoAsset>) -> Vec<CryptoAsset> {
        let mut by_id: BTreeMap<String, CryptoAsset> = BTreeMap::new();
        for a in assets {
            match by_id.get_mut(&a.id) {
                Some(have) => have.merge(a),
                None => {
                    let mut a = a;
                    a.merge(CryptoAsset { occurrences: Vec::new(), providers: Vec::new(), ..a.clone() });
                    by_id.insert(a.id.clone(), a);
                }
            }
        }
        by_id.into_values().collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn occ(path: &str, symbol: &str, level: EvidenceLevel, test_only: bool) -> Occurrence {
        Occurrence { path: path.into(), symbol: symbol.into(), level, test_only }
    }

    fn asset(name: &str, props: serde_json::Value, occurrences: Vec<Occurrence>, providers: &[&str]) -> CryptoAsset {
        CryptoAsset {
            id: CryptoAsset::identity(AssetType::Algorithm, name, Some("2.16.840.1.101.3.4.2.1")),
            asset_type: AssetType::Algorithm,
            name: name.into(),
            crypto_properties: props,
            occurrences,
            providers: providers.iter().map(|p| p.to_string()).collect(),
        }
    }

    #[test]
    fn s1961_identity_form() {
        assert_eq!(
            CryptoAsset::identity(AssetType::Algorithm, "SHA-256", Some("2.16.840.1.101.3.4.2.1")),
            "crypto/algorithm/sha-256@2.16.840.1.101.3.4.2.1"
        );
        assert_eq!(CryptoAsset::identity(AssetType::Protocol, "TLS", None), "crypto/protocol/tls");
        assert_eq!(CryptoAsset::identity(AssetType::Algorithm, "SHA-512/256", None), "crypto/algorithm/sha-512-256");
        assert_eq!(CryptoAsset::identity(AssetType::Algorithm, "ChaCha20 Poly1305", None), "crypto/algorithm/chacha20-poly1305");
    }

    #[test]
    fn s1961_levels_are_ordered_and_round_trip() {
        assert!(EvidenceLevel::Imported < EvidenceLevel::Linked && EvidenceLevel::Linked < EvidenceLevel::Used);
        for l in EvidenceLevel::ALL {
            assert_eq!(serde_json::from_value::<EvidenceLevel>(json!(l.as_str())).unwrap(), l);
            assert_eq!(EvidenceLevel::parse(l.as_str()), Some(l));
        }
        for t in AssetType::ALL {
            assert_eq!(serde_json::from_value::<AssetType>(json!(t.as_str())).unwrap(), t);
            assert_eq!(AssetType::parse(t.as_str()), Some(t));
        }
        assert!(serde_json::from_value::<EvidenceLevel>(json!("called")).is_err());
        assert!(serde_json::from_value::<AssetType>(json!("certificate")).is_err(), "reserved for the next spec");
        assert_eq!(EvidenceLevel::parse("called"), None);
    }

    #[test]
    fn s1961_merge_by_identity() {
        let first = asset(
            "SHA-256",
            json!({"assetType": "algorithm", "from": "first"}),
            vec![occ("main.go", "crypto/sha256", EvidenceLevel::Imported, false), occ("x_test.go", "crypto/sha256", EvidenceLevel::Imported, true)],
            &["pkg:golang/stdlib@v1.27.3"],
        );
        let second = asset(
            "SHA-256",
            json!({"assetType": "algorithm", "from": "second"}),
            vec![
                occ("main.go", "crypto/sha256", EvidenceLevel::Imported, false),
                occ("x_test.go", "crypto/sha256", EvidenceLevel::Used, false),
                occ("bin/app", "crypto/sha256", EvidenceLevel::Linked, false),
            ],
            &["pkg:golang/stdlib@v1.27.3", "pkg:golang/stdlib@v1.26.0"],
        );
        let other = asset("MD5", json!({}), vec![occ("a.go", "crypto/md5", EvidenceLevel::Imported, true)], &[]);
        let merged = CryptoAsset::merge_all(vec![first, other, second]);
        assert_eq!(merged.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["MD5", "SHA-256"], "sorted by id");
        let sha = &merged[1];
        assert_eq!(sha.crypto_properties["from"], "first", "the first finding's properties win");
        assert_eq!(sha.occurrences.len(), 3, "unioned by (path, symbol)");
        let x = sha.occurrences.iter().find(|o| o.path == "x_test.go").unwrap();
        assert_eq!((x.level, x.test_only), (EvidenceLevel::Used, false), "stronger level; test-only only if both are");
        assert_eq!(sha.providers, ["pkg:golang/stdlib@v1.26.0", "pkg:golang/stdlib@v1.27.3"]);
        assert_eq!(sha.strongest(), Some(EvidenceLevel::Used));
        assert!(!sha.test_only());
        assert!(merged[0].test_only());
        assert!(!asset("X", json!({}), vec![], &[]).test_only(), "no occurrence is not test-only");
    }

    #[test]
    fn s1961_a_lone_asset_is_normalised_too() {
        let a = asset(
            "AES",
            json!({}),
            vec![occ("b.go", "crypto/aes", EvidenceLevel::Imported, false), occ("a.go", "crypto/aes", EvidenceLevel::Imported, false), occ("a.go", "crypto/aes", EvidenceLevel::Imported, false)],
            &["pkg:z", "pkg:a", "pkg:a"],
        );
        let merged = CryptoAsset::merge_all(vec![a]);
        assert_eq!(merged[0].occurrences.iter().map(|o| o.path.as_str()).collect::<Vec<_>>(), ["a.go", "b.go"]);
        assert_eq!(merged[0].providers, ["pkg:a", "pkg:z"]);
    }
}
