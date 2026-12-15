//! Spec 1961 (#1810): the cryptography Go code uses or ships, as
//! cryptographic assets (a CBOM). Opt-in with `sbom scan --cbom`
//! (`selection::FlagState::kept_out_by`).
//!
//! Source: the import declarations of every `*.go` file the shared walker
//! reaches (`vendor/` and other default-skipped directories are not
//! reached), read by [`imports::imports`]. Each public crypto package
//! imported maps, through [`table`], to the assets it provides, with an
//! occurrence at level `imported`.
//!
//! Binaries: the Go-binary reader, under `--cbom`, also reads each Go
//! binary's function table ([`pclntab`]) and hands the linked public crypto
//! packages over as an internal fact; each becomes an occurrence at level
//! `linked`, located at the binary.

pub(crate) mod imports;
pub(crate) mod pclntab;
pub(crate) mod providers;
pub(crate) mod table;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use waybill_common::crypto::{CryptoAsset, EvidenceLevel, Occurrence};

use crate::scan_fs::walk_registry::{ReaderId, ReaderRegistration, SharedWalkerContext};

/// The `*.go` files the walk reached.
#[derive(Default, Debug)]
struct State {
    files: Vec<PathBuf>,
}

fn on_go_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    if path.extension().and_then(|e| e.to_str()) != Some("go") {
        return;
    }
    let Some(state) = ctx.state::<Mutex<State>>(ReaderId::GO_CRYPTO) else {
        return;
    };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.files.push(path.to_path_buf());
}

fn extract_paths(registration: &ReaderRegistration) -> Vec<PathBuf> {
    let Some(mutex) = registration.state.as_ref().and_then(|s| s.downcast_ref::<Mutex<State>>()) else {
        return Vec::new();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    let mut files = std::mem::take(&mut guard.files);
    files.sort();
    files
}

/// `path` relative to `root`, `/`-separated; the file name when it is not
/// under the root.
pub(crate) fn relative(path: &Path, root: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    parts.join("/")
}

/// What the scan found, before providers are resolved.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Findings {
    pub(crate) assets: Vec<CryptoAsset>,
    /// Public crypto packages the table does not know (a newer Go release).
    pub(crate) unmapped: BTreeSet<String>,
}

impl Findings {
    /// Records that `package` was seen at `path` with `level`.
    pub(crate) fn add(&mut self, package: &str, path: &str, level: EvidenceLevel, test_only: bool) {
        if !table::is_public_crypto(package) {
            return;
        }
        match table::lookup(package) {
            table::Lookup::Assets(rows) => {
                for row in rows {
                    if let Some(mut asset) = row.asset() {
                        asset.occurrences.push(Occurrence { path: path.to_string(), symbol: package.to_string(), level, test_only });
                        self.assets.push(asset);
                    }
                }
            }
            table::Lookup::NoAlgorithm => {}
            table::Lookup::Unmapped => {
                self.unmapped.insert(table::normalise(package).to_string());
            }
        }
    }

    pub(crate) fn merged(self) -> Findings {
        Findings { assets: CryptoAsset::merge_all(self.assets), unmapped: self.unmapped }
    }
}

/// The binary findings of the Go-binary reader's fact, under `root`, and
/// the binaries whose function table was not read, with why.
pub(crate) fn binary_findings(
    linked: &[super::go_binary::LinkedCrypto],
    root: &Path,
    found: &mut Findings,
) -> Vec<(String, pclntab::Unread)> {
    let mut unread = Vec::new();
    for b in linked {
        let rel = relative(&b.path, root);
        match &b.linked {
            Ok(packages) => {
                for package in packages {
                    found.add(package, &rel, EvidenceLevel::Linked, false);
                }
            }
            Err(why) => unread.push((rel, *why)),
        }
    }
    unread
}

/// The source findings of `files`, under `root`.
pub(crate) fn source_findings(files: &[PathBuf], root: &Path) -> Findings {
    let mut found = Findings::default();
    for file in files {
        let Ok(bytes) = std::fs::read(file) else {
            tracing::debug!(file = %file.display(), "go_crypto: cannot read a Go source file");
            continue;
        };
        let rel = relative(file, root);
        let test_only = rel.ends_with("_test.go");
        for package in imports::imports(&bytes) {
            found.add(&package, &rel, EvidenceLevel::Imported, test_only);
        }
    }
    found
}

/// Spec 1961 (research R11): what the crypto inventory covers, and what it
/// could not read. C331, written whenever `--cbom` is given.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CryptoCoverage {
    /// The catalogers that looked for cryptography.
    pub(crate) detectors: BTreeSet<String>,
    /// The evidence levels they could establish.
    pub(crate) evidence: BTreeSet<EvidenceLevel>,
    /// Go binaries whose function table was not read: (path, why).
    pub(crate) binaries_unread: BTreeSet<(String, pclntab::Unread)>,
    /// Public crypto packages the table does not map (a newer Go release).
    pub(crate) packages_unmapped: BTreeSet<String>,
    /// Occurrences whose providing component was not found.
    pub(crate) providers_unresolved: usize,
}

impl CryptoCoverage {
    fn wire(&self) -> serde_json::Value {
        serde_json::json!({
            "binaries_unread": self.binaries_unread.iter().map(|(path, why)| serde_json::json!({"path": path, "reason": why.as_str()})).collect::<Vec<_>>(),
            "detectors": self.detectors,
            "evidence": self.evidence.iter().map(|l| l.as_str()).collect::<Vec<_>>(),
            "packages_unmapped": self.packages_unmapped,
            "providers_unresolved": self.providers_unresolved,
        })
    }

    /// Across archive members: everything combined, nothing dropped.
    fn union(a: &CryptoCoverage, b: &CryptoCoverage) -> CryptoCoverage {
        CryptoCoverage {
            detectors: a.detectors.union(&b.detectors).cloned().collect(),
            evidence: a.evidence.union(&b.evidence).copied().collect(),
            binaries_unread: a.binaries_unread.union(&b.binaries_unread).cloned().collect(),
            packages_unmapped: a.packages_unmapped.union(&b.packages_unmapped).cloned().collect(),
            providers_unresolved: a.providers_unresolved + b.providers_unresolved,
        }
    }

    /// A member's binary paths, under the archive (`/`-separated).
    fn rebase(&mut self, mount: &dyn Fn(&Path) -> PathBuf) {
        self.binaries_unread = std::mem::take(&mut self.binaries_unread)
            .into_iter()
            .map(|(path, why)| (relative(&mount(Path::new(&path)), Path::new("")), why))
            .collect();
    }
}

/// C331's key.
pub(crate) const COVERAGE_KEY: &str = "waybill:crypto-coverage";

/// Spec 1961: the cataloger's coverage, for `read_all` (internal).
pub(crate) static COVERAGE: crate::scan_fs::catalog::facts::FactDecl<CryptoCoverage> =
    crate::scan_fs::catalog::facts::FactDecl {
        id: "go-crypto-coverage",
        rule: crate::scan_fs::catalog::facts::Rule::KeepFirst,
        to_json: None,
    };

/// Spec 1961: C331. The provider pass adds its unresolved count; archive
/// members' records are combined into the parent's.
pub(crate) static COVERAGE_DOC: crate::scan_fs::catalog::facts::DocumentFact<CryptoCoverage> =
    crate::scan_fs::catalog::facts::DocumentFact {
        id: "go-crypto-coverage",
        keys: &[COVERAGE_KEY],
        rows: |c| vec![crate::scan_fs::catalog::facts::Row::new(COVERAGE_KEY, c.wire())],
        across: crate::scan_fs::catalog::facts::Across::Union(CryptoCoverage::union),
        rebase: Some(CryptoCoverage::rebase),
    };

/// Spec 1961: the Go crypto cataloger.
pub(crate) struct GoCryptoCataloger;

impl crate::scan_fs::catalog::Cataloger for GoCryptoCataloger {
    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        ReaderId::GO_CRYPTO
    }

    /// It emits cryptographic assets, not package entries, so `covers()` is
    /// empty: its failure does not make Go's packages incomplete. Its tags,
    /// as the licence-file cataloger's, say what it reads: Go (`golang`),
    /// source and analyzed binaries.
    fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
        use crate::scan_fs::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("golang"), Tier("analyzed"), Tier("source"), Evidence("binary"), Evidence("file")]
    }

    /// Spec 1961 (US2): the Go binaries' linked crypto packages.
    fn inputs(&self) -> &'static [crate::scan_fs::catalog::inputs::InputDecl] {
        &[crate::scan_fs::catalog::inputs::InputDecl { producer: ReaderId::GO_BINARY, fact: "go-binary-linked-crypto" }]
    }

    fn registration(&self, _ctx: &crate::scan_fs::catalog::CatalogContext<'_>) -> anyhow::Result<ReaderRegistration> {
        Ok(ReaderRegistration {
            reader_id: ReaderId::GO_CRYPTO,
            patterns: crate::scan_fs::walk_registry::globset_from_patterns(&["**/*.go"])?,
            state: Some(Arc::new(Mutex::new(State::default()))),
            on_file: Some(on_go_file),
            on_dir: None,
            descend_into: None,
        })
    }

    fn finalize(
        &self,
        ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<crate::scan_fs::catalog::CatalogOutput, crate::scan_fs::catalog::CatalogError> {
        let mut found = source_findings(&extract_paths(registration), ctx.root);
        let mut coverage = CryptoCoverage {
            detectors: [ReaderId::GO_CRYPTO.as_str().to_string()].into(),
            evidence: [EvidenceLevel::Imported].into(),
            ..CryptoCoverage::default()
        };
        if let crate::scan_fs::catalog::inputs::Input::Present(linked) = ctx.inputs.get(&super::go_binary::LINKED_CRYPTO) {
            coverage.evidence.insert(EvidenceLevel::Linked);
            coverage.binaries_unread = binary_findings(linked, ctx.root, &mut found).into_iter().collect();
        }
        let found = found.merged();
        coverage.packages_unmapped = found.unmapped;
        Ok(crate::scan_fs::catalog::CatalogOutput::default()
            .with_crypto_assets(found.assets)
            .with_fact(&COVERAGE, coverage))
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1961_coverage_across_archive_members() {
        let parent = CryptoCoverage {
            detectors: ["go_crypto".to_string()].into(),
            evidence: [EvidenceLevel::Imported].into(),
            binaries_unread: [("bin/a".to_string(), pclntab::Unread::NoTable)].into(),
            packages_unmapped: ["golang.org/x/crypto/x".to_string()].into(),
            providers_unresolved: 2,
        };
        let mut member = CryptoCoverage {
            detectors: ["go_crypto".to_string()].into(),
            evidence: [EvidenceLevel::Linked].into(),
            binaries_unread: [("bin/b".to_string(), pclntab::Unread::GoBefore116)].into(),
            packages_unmapped: ["golang.org/x/crypto/y".to_string()].into(),
            providers_unresolved: 3,
        };
        member.rebase(&|p: &Path| PathBuf::from("dist/app.tar!").join(p));
        assert_eq!(member.binaries_unread, [("dist/app.tar!/bin/b".to_string(), pclntab::Unread::GoBefore116)].into());
        let all = CryptoCoverage::union(&parent, &member);
        assert_eq!(all.providers_unresolved, 5);
        assert_eq!(all.evidence, [EvidenceLevel::Imported, EvidenceLevel::Linked].into());
        assert_eq!(all.binaries_unread.len(), 2);
        assert_eq!(all.packages_unmapped.len(), 2);
        assert_eq!(
            all.wire(),
            serde_json::json!({
                "binaries_unread": [{"path": "bin/a", "reason": "no-table"}, {"path": "dist/app.tar!/bin/b", "reason": "go-before-1.16"}],
                "detectors": ["go_crypto"], "evidence": ["imported", "linked"],
                "packages_unmapped": ["golang.org/x/crypto/x", "golang.org/x/crypto/y"], "providers_unresolved": 5,
            })
        );
    }

    #[test]
    fn s1961_source_findings() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let write = |rel: &str, body: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, body).unwrap();
            p
        };
        let files = vec![
            write("main.go", "package main\nimport (\n\t\"crypto/sha256\"\n\t\"crypto/rand\"\n\t\"golang.org/x/crypto/waybillfixturenew\"\n)\n"),
            write("util/hash.go", "package util\nimport \"crypto/sha256\"\n// \"crypto/des\"\nvar s = \"crypto/des\"\n"),
            write("util/hash_test.go", "package util\nimport \"crypto/md5\"\n"),
            write("internal.go", "package p\nimport \"crypto/internal/fips140/aes\"\n"),
        ];
        let found = source_findings(&files, &root).merged();
        let names: Vec<&str> = found.assets.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["MD5", "SHA-224", "SHA-256"], "sorted by id; no DES, nothing internal, no rand");
        let sha = found.assets.iter().find(|a| a.name == "SHA-256").unwrap();
        let places: Vec<(&str, bool)> = sha.occurrences.iter().map(|o| (o.path.as_str(), o.test_only)).collect();
        assert_eq!(places, [("main.go", false), ("util/hash.go", false)]);
        assert!(found.assets.iter().find(|a| a.name == "MD5").unwrap().test_only());
        assert_eq!(found.unmapped.iter().collect::<Vec<_>>(), ["golang.org/x/crypto/waybillfixturenew"]);
        assert!(found.assets.iter().all(|a| a.strongest() == Some(EvidenceLevel::Imported)));
    }
}
