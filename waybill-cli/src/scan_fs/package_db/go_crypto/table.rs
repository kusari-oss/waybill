//! Spec 1961 (research R9): the Go package → cryptographic asset table.
//!
//! The table is `packages.tsv`, written from each package's own
//! documentation and embedded at build time. A package maps to the assets
//! it provides, to none (a package with no algorithm meaning), or is not in
//! the table (counted as unmapped in the coverage record).

use std::sync::OnceLock;

use waybill_common::crypto::{AssetType, CryptoAsset};

const TABLE: &str = include_str!("packages.tsv");

/// One row of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    /// The import path, without a trailing `/...`.
    pub(crate) package: String,
    /// `true` when the row covers the package and every subpackage.
    pub(crate) subpackages: bool,
    /// `None` for a package with no algorithm meaning.
    pub(crate) asset_type: Option<AssetType>,
    pub(crate) name: String,
    pub(crate) family: Option<String>,
    /// The CycloneDX primitive (algorithm) or protocol type.
    pub(crate) kind: String,
    pub(crate) oid: Option<String>,
    pub(crate) quantum: Option<u8>,
    pub(crate) source: Option<String>,
}

/// What the table says about a package.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Lookup<'a> {
    Assets(Vec<&'a Row>),
    NoAlgorithm,
    Unmapped,
}

fn field(f: &str) -> Option<String> {
    (f != "-" && !f.is_empty()).then(|| f.to_string())
}

/// Parses the table; an error names the line.
pub(crate) fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [package, asset_type, name, family, kind, oid, quantum, source] = cols[..] else {
            return Err(format!("line {}: expected 8 tab-separated columns, found {}", n + 1, cols.len()));
        };
        let (package, subpackages) = match package.strip_suffix("/...") {
            Some(p) => (p, true),
            None => (package, false),
        };
        let asset_type = match asset_type {
            "none" => None,
            other => Some(AssetType::parse(other).ok_or_else(|| format!("line {}: asset_type {other:?}", n + 1))?),
        };
        let quantum = match field(quantum) {
            Some(q) => Some(q.parse::<u8>().map_err(|e| format!("line {}: quantum {q:?}: {e}", n + 1))?),
            None => None,
        };
        rows.push(Row {
            package: package.to_string(),
            subpackages,
            asset_type,
            name: name.to_string(),
            family: field(family),
            kind: kind.to_string(),
            oid: field(oid),
            quantum,
            source: field(source),
        });
    }
    Ok(rows)
}

/// The embedded table. A table that does not parse is a programming error
/// the unit tests catch; at run time it reads as empty, so every crypto
/// package is counted as unmapped rather than misreported.
pub(crate) fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        parse(TABLE).unwrap_or_else(|e| {
            tracing::error!(error = e.as_str(), "the Go crypto package table does not parse");
            Vec::new()
        })
    })
}

/// The import path as the table knows it: the standard library's vendored
/// copy of x/crypto is x/crypto.
pub(crate) fn normalise(package: &str) -> &str {
    package.strip_prefix("vendor/").unwrap_or(package)
}

/// A public cryptographic package: under `crypto` or `golang.org/x/crypto`,
/// with no `internal` path element (research R4: Go's FIPS module and other
/// internals are linked by any crypto use and say nothing about the
/// program's).
pub(crate) fn is_public_crypto(package: &str) -> bool {
    let p = normalise(package);
    let under = p == "crypto"
        || p.starts_with("crypto/")
        || p == "golang.org/x/crypto"
        || p.starts_with("golang.org/x/crypto/");
    under && !p.split('/').any(|e| e == "internal")
}

/// Whether a public crypto package comes from the standard library (its own
/// packages and its vendored x/crypto), or from the x/crypto module.
pub(crate) fn from_stdlib(package: &str) -> bool {
    package.starts_with("vendor/") || package == "crypto" || package.starts_with("crypto/")
}

/// What the table says about `package`.
pub(crate) fn lookup(package: &str) -> Lookup<'static> {
    let p = normalise(package);
    let exact: Vec<&Row> = rows().iter().filter(|r| !r.subpackages && r.package == p).collect();
    let found: Vec<&Row> = if exact.is_empty() {
        rows().iter().filter(|r| r.subpackages && (p == r.package || p.starts_with(&format!("{}/", r.package)))).collect()
    } else {
        exact
    };
    if found.is_empty() {
        return Lookup::Unmapped;
    }
    let assets: Vec<&Row> = found.into_iter().filter(|r| r.asset_type.is_some()).collect();
    if assets.is_empty() {
        Lookup::NoAlgorithm
    } else {
        Lookup::Assets(assets)
    }
}

/// The functions an algorithm of this primitive performs (CycloneDX
/// `cryptoFunctions`).
fn functions(primitive: &str) -> &'static [&'static str] {
    match primitive {
        "hash" | "xof" => &["digest"],
        "mac" => &["tag"],
        "kdf" => &["keyderive"],
        "signature" => &["sign", "verify"],
        "key-agree" => &["keygen", "keyderive"],
        "kem" => &["keygen", "encapsulate", "decapsulate"],
        "block-cipher" | "stream-cipher" | "ae" | "pke" => &["encrypt", "decrypt"],
        _ => &[],
    }
}

impl Row {
    /// The asset this row names, with no occurrences or providers yet.
    /// `None` for a row with no algorithm meaning.
    pub(crate) fn asset(&self) -> Option<CryptoAsset> {
        let asset_type = self.asset_type?;
        let props = match asset_type {
            AssetType::Algorithm => {
                let mut algo = serde_json::Map::new();
                algo.insert("primitive".into(), self.kind.clone().into());
                if let Some(f) = &self.family {
                    algo.insert("algorithmFamily".into(), f.clone().into());
                }
                let funcs = functions(&self.kind);
                if !funcs.is_empty() {
                    algo.insert("cryptoFunctions".into(), funcs.iter().map(|f| serde_json::Value::from(*f)).collect());
                }
                if let Some(q) = self.quantum {
                    algo.insert("nistQuantumSecurityLevel".into(), q.into());
                }
                let mut props = serde_json::json!({"assetType": "algorithm", "algorithmProperties": algo});
                if let (Some(oid), Some(map)) = (&self.oid, props.as_object_mut()) {
                    map.insert("oid".into(), oid.clone().into());
                }
                props
            }
            AssetType::Protocol => serde_json::json!({"assetType": "protocol", "protocolProperties": {"type": self.kind}}),
        };
        Some(CryptoAsset {
            id: CryptoAsset::identity(asset_type, &self.name, self.oid.as_deref()),
            asset_type,
            name: self.name.clone(),
            crypto_properties: props,
            occurrences: Vec::new(),
            providers: Vec::new(),
        })
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use serde_json::Value;

    /// `go list std` with go1.27.3, public crypto packages
    /// (`specs/1961-cbom-crypto-assets/measurements/go-binaries.md`).
    const GO_1_27_PUBLIC_CRYPTO: &[&str] = &[
        "crypto", "crypto/aes", "crypto/cipher", "crypto/des", "crypto/dsa", "crypto/ecdh", "crypto/ecdsa",
        "crypto/ed25519", "crypto/elliptic", "crypto/fips140", "crypto/hkdf", "crypto/hmac", "crypto/hpke",
        "crypto/md5", "crypto/mldsa", "crypto/mlkem", "crypto/mlkem/mlkemtest", "crypto/pbkdf2", "crypto/rand",
        "crypto/rc4", "crypto/rsa", "crypto/sha1", "crypto/sha256", "crypto/sha3", "crypto/sha512", "crypto/subtle",
        "crypto/tls", "crypto/x509", "crypto/x509/pkix",
    ];

    fn schema(name: &str) -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/schemas").join(name);
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    fn strings(v: &Value) -> Vec<String> {
        v.as_array().unwrap().iter().filter_map(|x| x.as_str().map(str::to_string)).collect()
    }

    #[test]
    fn s1961_the_table_parses() {
        let rows = parse(TABLE).unwrap();
        assert!(rows.len() > 60, "{}", rows.len());
        assert_eq!(rows.len(), super::rows().len());
        assert!(parse("crypto/x\talgorithm\tX\n").unwrap_err().contains("line 1"));
        assert!(parse("crypto/x\tcert\tX\t-\t-\t-\t-\t-\n").unwrap_err().contains("asset_type"));
    }

    #[test]
    fn s1961_every_go_1_27_public_crypto_package_is_mapped_or_generic() {
        for p in GO_1_27_PUBLIC_CRYPTO {
            assert_ne!(lookup(p), Lookup::Unmapped, "{p} is not in the table");
        }
    }

    #[test]
    fn s1961_families_and_kinds_are_cyclonedx_vocabulary() {
        let defs = schema("cryptography-defs.schema.json");
        let families = strings(&defs["definitions"]["algorithmFamiliesEnum"]["enum"]);
        let cdx = schema("cyclonedx-1.7.json");
        let crypto = &cdx["definitions"]["cryptoProperties"]["properties"];
        let primitives = strings(&crypto["algorithmProperties"]["properties"]["primitive"]["enum"]);
        let protocols = strings(&crypto["protocolProperties"]["properties"]["type"]["enum"]);
        let functions_enum = strings(&crypto["algorithmProperties"]["properties"]["cryptoFunctions"]["items"]["enum"]);
        for r in rows() {
            match r.asset_type {
                Some(AssetType::Algorithm) => {
                    assert!(primitives.contains(&r.kind), "{} {}: primitive {}", r.package, r.name, r.kind);
                    for f in functions(&r.kind) {
                        assert!(functions_enum.iter().any(|e| e == f), "{f}");
                    }
                }
                Some(AssetType::Protocol) => assert!(protocols.contains(&r.kind), "{} {}: protocol {}", r.package, r.name, r.kind),
                None => assert!(r.family.is_none() && r.oid.is_none() && r.quantum.is_none(), "{}", r.package),
            }
            if let Some(f) = &r.family {
                assert!(families.contains(f), "{} {}: family {f} is not in CycloneDX 1.7's vocabulary", r.package, r.name);
            }
        }
    }

    #[test]
    fn s1961_every_stated_fact_has_a_source() {
        for r in rows() {
            if r.quantum.is_some() || r.oid.is_some() {
                assert!(r.source.is_some(), "{} {}: an oid or level without a source", r.package, r.name);
            }
            if let Some(q) = r.quantum {
                assert_eq!(q, 0, "{} {}: only level 0 is stated in this spec (research R9)", r.package, r.name);
                assert!(r.source.as_deref().unwrap().contains("IR8547"), "{}", r.name);
            }
        }
    }

    #[test]
    fn s1961_rows_are_well_formed() {
        let mut seen = std::collections::BTreeSet::new();
        for r in rows() {
            assert!(!r.subpackages || r.asset_type.is_none(), "{}/...: a prefix row maps to none only", r.package);
            assert!(seen.insert((r.package.clone(), r.name.clone(), r.subpackages)), "{} {} repeated", r.package, r.name);
            assert!(is_public_crypto(&r.package), "{}", r.package);
        }
    }

    #[test]
    fn s1961_lookup() {
        let names = |p: &str| match lookup(p) {
            Lookup::Assets(rows) => rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>(),
            other => panic!("{p}: {other:?}"),
        };
        assert_eq!(names("crypto/sha256"), ["SHA-224", "SHA-256"]);
        assert_eq!(names("vendor/golang.org/x/crypto/chacha20poly1305"), ["ChaCha20-Poly1305"]);
        assert_eq!(names("crypto/rsa").len(), 4);
        assert_eq!(lookup("crypto/rand"), Lookup::NoAlgorithm);
        assert_eq!(lookup("golang.org/x/crypto/acme/autocert"), Lookup::NoAlgorithm, "a prefix row");
        assert_eq!(lookup("golang.org/x/crypto/waybillfixturenew"), Lookup::Unmapped);
        assert_eq!(lookup("crypto/waybill-fixture"), Lookup::Unmapped);
    }

    #[test]
    fn s1961_public_packages_and_their_provider() {
        for (p, public) in [
            ("crypto/sha256", true),
            ("crypto", true),
            ("crypto/internal/fips140/sha256", false),
            ("crypto/tls/internal/fips140tls", false),
            ("vendor/golang.org/x/crypto/chacha20poly1305", true),
            ("golang.org/x/crypto/internal/poly1305", false),
            ("golang.org/x/cryptographic", false),
            ("cryptography", false),
            ("example.invalid/crypto/aes", false),
        ] {
            assert_eq!(is_public_crypto(p), public, "{p}");
        }
        assert!(from_stdlib("crypto/aes") && from_stdlib("vendor/golang.org/x/crypto/chacha20"));
        assert!(!from_stdlib("golang.org/x/crypto/argon2"));
    }

    #[test]
    fn s1961_a_row_becomes_an_asset() {
        let sha = lookup("crypto/sha256");
        let Lookup::Assets(rows) = sha else { panic!() };
        let a = rows[1].asset().unwrap();
        assert_eq!(a.id, "crypto/algorithm/sha-256@2.16.840.1.101.3.4.2.1");
        assert_eq!(
            a.crypto_properties,
            serde_json::json!({"assetType": "algorithm", "oid": "2.16.840.1.101.3.4.2.1",
                "algorithmProperties": {"primitive": "hash", "algorithmFamily": "SHA-2", "cryptoFunctions": ["digest"]}})
        );
        let Lookup::Assets(rows) = lookup("crypto/ecdsa") else { panic!() };
        assert_eq!(rows[0].asset().unwrap().crypto_properties["algorithmProperties"]["nistQuantumSecurityLevel"], 0);
        let Lookup::Assets(rows) = lookup("crypto/tls") else { panic!() };
        let tls = rows[0].asset().unwrap();
        assert_eq!(tls.id, "crypto/protocol/tls");
        assert_eq!(tls.crypto_properties, serde_json::json!({"assetType": "protocol", "protocolProperties": {"type": "tls"}}));
    }
}
