//! Spec 1645 (#1662): one library, one component, when the curated
//! embedded-version scanner and an installed-library record (pkg-config,
//! CMake package version) name or version it differently.
//!
//! [`reconcile`] runs once per scan, after the installed-library entries are
//! spliced in ahead of the binary entries. For each file a curated match was
//! read from, it looks at the records whose own library files include that
//! file (research R1) and gives a verdict (data-model):
//! - `merge`: exactly one record has one of the library's names
//!   ([`CuratedLibrary::names`]) and an agreeing version ([`versions_agree`]);
//! - `version-disagrees`: a record has a qualifying name, none an agreeing
//!   version;
//! - `name-unrelated`: no record has a qualifying name;
//! - `ambiguous`: two or more records qualify, so none is picked.
//!
//! On `merge` it rewrites the record and the curated entry to one PURL,
//! `pkg:generic/<slug>@<record version>`, and every `depends` naming an old
//! PURL (R2). The deduplicator then merges them as it merges any equal PURLs.

use std::collections::BTreeMap;

use waybill_common::types::purl::{encode_purl_segment, Purl};

use crate::scan_fs::binary::identity::IdentityCatalog;
use crate::scan_fs::binary::version_strings::CuratedLibrary;
use crate::scan_fs::package_db::PackageDbEntry;

/// The mechanisms the installed-library reader emits (spec 1531).
// Spec 1710 (research R5): not `cmake-package-config`; reconciliation
// renames a library to a record's `name@version`, and a versionless package
// has no version.
const RECORD_MECHANISMS: [waybill_common::types::vocab::SourceMechanism; 2] = [waybill_common::types::vocab::SourceMechanism::PkgConfig, waybill_common::types::vocab::SourceMechanism::CmakePackageVersion];
const CURATED_EVIDENCE: waybill_common::types::vocab::EvidenceKind = waybill_common::types::vocab::EvidenceKind::EmbeddedVersionString;

/// The verdict for one file a curated match was read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Merge,
    VersionDisagrees,
    NameUnrelated,
    Ambiguous,
}

impl Verdict {
    fn as_str(self) -> &'static str {
        match self {
            Verdict::Merge => "merge",
            Verdict::VersionDisagrees => "version-disagrees",
            Verdict::NameUnrelated => "name-unrelated",
            Verdict::Ambiguous => "ambiguous",
        }
    }
}

/// FR-005: equal, or the curated version followed by a `.` begins the
/// record's (`6.6` agrees with `6.6.20251230`, not with `6.60`).
pub fn versions_agree(curated: &str, record: &str) -> bool {
    curated == record || record.strip_prefix(curated).is_some_and(|rest| rest.starts_with('.'))
}

/// The record's mechanism as text: it is part of a sort key below, which
/// orders by the text.
fn record_mechanism(e: &PackageDbEntry) -> Option<&'static str> {
    waybill_common::types::vocab::source_mechanism(&e.extra_annotations).filter(|m| RECORD_MECHANISMS.contains(m)).map(waybill_common::types::vocab::SourceMechanism::as_str)
}

/// One file claimed by a curated entry and at least one record with a
/// different PURL.
#[derive(Debug)]
pub struct Finding {
    pub curated: usize,
    pub library: CuratedLibrary,
    pub file: String,
    /// Indices of the records claiming `file`, sorted by (mechanism, name,
    /// version).
    pub records: Vec<usize>,
    pub verdict: Verdict,
    /// The record to merge with, on `merge`.
    pub merge_with: Option<usize>,
}

impl Finding {
    /// The `shared_file` census value (contracts/wire.md).
    pub fn to_json(&self, entries: &[PackageDbEntry]) -> String {
        let c = &entries[self.curated];
        let records: Vec<serde_json::Value> = self
            .records
            .iter()
            .map(|&i| {
                let r = &entries[i];
                serde_json::json!({
                    "mechanism": record_mechanism(r),
                    "name": r.name,
                    "name_qualifies": self.library.names().contains(&r.name),
                    "version": r.version,
                    "version_agrees": versions_agree(&c.version, &r.version),
                })
            })
            .collect();
        serde_json::json!({
            "curated": { "library": self.library.slug(), "version": c.version },
            "file": self.file,
            "records": records,
            "verdict": self.verdict.as_str(),
        })
        .to_string()
    }
}

/// Every shared file and its verdict, in entry order.
pub fn findings(entries: &[PackageDbEntry], catalog: &'static IdentityCatalog) -> Vec<Finding> {
    let mut out = Vec::new();
    for (ci, c) in entries.iter().enumerate() {
        if c.evidence_kind != Some(CURATED_EVIDENCE) {
            continue;
        }
        let Some(library) = catalog.library(&c.name) else { continue };
        let file = &c.source_path;
        let mut records: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                record_mechanism(r).is_some() && r.purl != c.purl && r.extra_source_paths.iter().any(|p| p == file)
            })
            .map(|(i, _)| i)
            .collect();
        if records.is_empty() {
            continue;
        }
        records.sort_by(|&a, &b| {
            let key = |i: usize| (record_mechanism(&entries[i]), &entries[i].name, &entries[i].version);
            key(a).cmp(&key(b))
        });
        let named: Vec<usize> =
            records.iter().copied().filter(|&i| library.names().contains(&entries[i].name)).collect();
        let agreeing: Vec<usize> =
            named.iter().copied().filter(|&i| versions_agree(&c.version, &entries[i].version)).collect();
        let verdict = match (named.is_empty(), agreeing.len()) {
            (true, _) => Verdict::NameUnrelated,
            (false, 0) => Verdict::VersionDisagrees,
            (false, 1) => Verdict::Merge,
            (false, _) => Verdict::Ambiguous,
        };
        let merge_with = if verdict == Verdict::Merge { agreeing.first().copied() } else { None };
        out.push(Finding { curated: ci, library, file: file.clone(), records, verdict, merge_with });
    }
    out
}

/// Spec 1645: log every shared file, and unless `log_only`, rewrite each
/// `merge` pair to one PURL. Returns the number of pairs rewritten.
pub fn reconcile(entries: &mut [PackageDbEntry], log_only: bool, catalog: &'static IdentityCatalog) -> usize {
    let found = findings(entries, catalog);
    if tracing::enabled!(target: "waybill::version_census", tracing::Level::DEBUG) {
        for f in &found {
            tracing::debug!(target: "waybill::version_census", shared_file = %f.to_json(entries));
        }
    }
    if log_only {
        return 0;
    }
    let mut renamed: BTreeMap<String, Purl> = BTreeMap::new();
    let mut merged = 0;
    for f in found.iter().filter(|f| f.verdict == Verdict::Merge) {
        let Some(r) = f.merge_with else { continue };
        let version = entries[r].version.clone();
        let raw = format!("pkg:generic/{}@{}", encode_purl_segment(f.library.slug()), encode_purl_segment(&version));
        let Ok(purl) = Purl::new(&raw) else {
            tracing::warn!(target: "waybill::scan_fs::library_identity", purl = %raw, "spec 1645: unparseable merged PURL; pair left as it was");
            continue;
        };
        for i in [r, f.curated] {
            if entries[i].purl != purl {
                renamed.insert(entries[i].purl.as_str().to_string(), purl.clone());
                entries[i].purl = purl.clone();
            }
        }
        entries[r].name = f.library.slug().to_string();
        entries[f.curated].version = version;
        merged += 1;
    }
    if !renamed.is_empty() {
        for e in entries.iter_mut() {
            for d in e.depends.iter_mut() {
                if let Some(p) = renamed.get(d.as_str()) {
                    *d = p.as_str().to_string();
                }
            }
        }
    }
    merged
}

/// Spec 1685 (research R7, FR-003, FR-013): C253, a renamed record's
/// declared name.
pub const RECORD_DECLARED_NAME: &str = "waybill:record-declared-name";
const FINGERPRINT_EVIDENCE: waybill_common::types::vocab::EvidenceKind = waybill_common::types::vocab::EvidenceKind::SymbolFingerprint;

/// Spec 1685: what [`reconcile_fingerprints`] did, for its INFO line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FingerprintOutcome {
    pub merged: usize,
    pub renamed: usize,
    pub name_unrelated: usize,
    pub ambiguous: usize,
}

/// Spec 1685 (research R7): a symbol-set fingerprint entry on a file an
/// installed-library record lists becomes part of that record's component.
///
/// For each entry a library's symbol sets identified (evidence
/// `symbol-fingerprint`, no version; since spec 1965 every such library,
/// its names from the identity corpus), the records whose matched library
/// files (`extra_source_paths`) include its file:
/// - **merge:** exactly one carries one of the library's names. The
///   fingerprint entry takes its purl, name and version.
/// - **renamed (FR-013):** none qualifies, exactly one record lists the file,
///   and that record's matched library files are that file alone. The record
///   becomes `pkg:generic/<library>@<record version>`, keeps its declared
///   name in C253, and the fingerprint entry takes the same purl.
/// - **ambiguous:** two or more qualify, or a record listing the file
///   carries one of the library's names that another library also lists
///   (spec 1965, census T039: `libssl` is OpenSSL's and LibreSSL's; joining
///   through it would leave a component that no longer says which).
///   **name-unrelated:** otherwise. Neither changes anything.
///
/// The deduplicator then merges equal purls, as for spec 1645's pairs.
pub fn reconcile_fingerprints(
    entries: &mut [PackageDbEntry],
    catalog: &crate::scan_fs::binary::identity::IdentityCatalog,
) -> FingerprintOutcome {
    let mut out = FingerprintOutcome::default();
    let mut renamed: BTreeMap<String, Purl> = BTreeMap::new();
    for fi in 0..entries.len() {
        let f = &entries[fi];
        if f.evidence_kind != Some(FINGERPRINT_EVIDENCE) || !f.version.is_empty() {
            continue;
        }
        let library = f.name.clone();
        if !catalog.symbol_libraries().iter().any(|l| l.slug == library) {
            continue;
        }
        let record_names = catalog.names(&library);
        let file = f.source_path.clone();
        let records: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, r)| record_mechanism(r).is_some() && r.extra_source_paths.contains(&file))
            .map(|(i, _)| i)
            .collect();
        if records.is_empty() {
            continue;
        }
        let named: Vec<usize> =
            records.iter().copied().filter(|&i| record_names.iter().any(|n| *n == entries[i].name)).collect();
        if named.iter().any(|&i| catalog.shares_name(&entries[i].name)) {
            out.ambiguous += 1;
            continue;
        }
        let target = match (named.as_slice(), records.as_slice()) {
            ([r], _) => {
                out.merged += 1;
                *r
            }
            ([], [r]) if entries[*r].extra_source_paths.iter().all(|p| *p == file) => {
                let r = *r;
                let version = entries[r].version.clone();
                let raw = if version.is_empty() {
                    format!("pkg:generic/{}", encode_purl_segment(&library))
                } else {
                    format!("pkg:generic/{}@{}", encode_purl_segment(&library), encode_purl_segment(&version))
                };
                let Ok(purl) = Purl::new(&raw) else {
                    tracing::warn!(target: "waybill::scan_fs::library_identity", purl = %raw, "spec 1685: unparseable renamed PURL; record left as it was");
                    out.name_unrelated += 1;
                    continue;
                };
                let declared = std::mem::replace(&mut entries[r].name, library.clone());
                entries[r]
                    .extra_annotations
                    .insert(RECORD_DECLARED_NAME.to_string(), serde_json::Value::String(declared));
                renamed.insert(entries[r].purl.as_str().to_string(), purl.clone());
                entries[r].purl = purl;
                out.renamed += 1;
                r
            }
            ([], _) => {
                out.name_unrelated += 1;
                continue;
            }
            _ => {
                out.ambiguous += 1;
                continue;
            }
        };
        let (purl, name, version) =
            (entries[target].purl.clone(), entries[target].name.clone(), entries[target].version.clone());
        let f = &mut entries[fi];
        f.purl = purl;
        f.name = name;
        // Spec 1966 (FR-007): a record's version takes precedence over the
        // range the symbols gave.
        if !version.is_empty() {
            f.extra_annotations.remove(crate::scan_fs::binary::symbol_match::VERSION_RANGE_KEY);
        }
        f.version = version;
    }
    if !renamed.is_empty() {
        for e in entries.iter_mut() {
            for d in e.depends.iter_mut() {
                if let Some(p) = renamed.get(d.as_str()) {
                    *d = p.as_str().to_string();
                }
            }
        }
    }
    tracing::info!(
        target: "waybill::scan_fs::library_identity",
        merged = out.merged,
        renamed = out.renamed,
        name_unrelated = out.name_unrelated,
        ambiguous = out.ambiguous,
        "bundled-library fingerprint reconciliation (spec 1685)"
    );
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn entry(purl: &str, name: &str, version: &str, source: &str) -> PackageDbEntry {
        PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl: Purl::new(purl).unwrap(),
            name: name.into(),
            version: version.into(),
            arch: None,
            source_path: source.into(),
            depends: Vec::new(),
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            buildinfo_status: None,
            evidence_kind: None,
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

    const LIB: &str = "/t/lib/libncursesw.so.6";

    fn curated(slug: &str, version: &str, file: &str) -> PackageDbEntry {
        let mut e = entry(&format!("pkg:generic/{slug}@{version}"), slug, version, file);
        e.evidence_kind = Some(CURATED_EVIDENCE);
        e
    }

    fn record(mechanism: &str, name: &str, version: &str, files: &[&str]) -> PackageDbEntry {
        let mut e = entry(&format!("pkg:generic/{name}@{version}"), name, version, &format!("/t/{name}.pc"));
        e.extra_annotations.insert(waybill_common::types::vocab::SourceMechanism::KEY.into(), serde_json::json!(mechanism));
        e.extra_source_paths = files.iter().map(|f| f.to_string()).collect();
        e
    }

    fn verdicts(entries: &[PackageDbEntry]) -> Vec<Verdict> {
        findings(entries, crate::scan_fs::binary::identity::embedded()).into_iter().map(|f| f.verdict).collect()
    }

    #[test]
    fn s1645_versions_agree_at_a_dot() {
        assert!(versions_agree("6.6.20251230", "6.6.20251230"));
        assert!(versions_agree("6.6", "6.6.20251230"));
        assert!(versions_agree("2.7.5", "2.7.5.1"));
        assert!(!versions_agree("2.7.5", "2.7.50"));
        assert!(!versions_agree("23.0.0", "23.0.0git"));
        assert!(!versions_agree("23.0.0git", "23.0.0"));
        assert!(!versions_agree("6.6.20251230", "6.6"));
    }

    #[test]
    fn s1645_each_verdict() {
        let c = curated("ncurses", "6.6.20251230", LIB);
        let merge = [record("pkg-config", "ncursesw", "6.6.20251230", &[LIB]), c.clone()];
        assert_eq!(verdicts(&merge), [Verdict::Merge]);
        let disagree = [record("pkg-config", "ncursesw", "6.5.20240427", &[LIB]), c.clone()];
        assert_eq!(verdicts(&disagree), [Verdict::VersionDisagrees]);
        let unrelated = [record("pkg-config", "waybill-fixture-foo", "6.6.20251230", &[LIB]), c.clone()];
        assert_eq!(verdicts(&unrelated), [Verdict::NameUnrelated]);
        let two = [
            record("pkg-config", "ncursesw", "6.6.20251230", &[LIB]),
            record("cmake-package-version", "ncursestw", "6.6.20251230", &[LIB]),
            c.clone(),
        ];
        assert_eq!(verdicts(&two), [Verdict::Ambiguous]);
        // One agreeing record among a disagreeing one with a qualifying name.
        let one_of_two = [
            record("pkg-config", "ncursesw", "6.6.20251230", &[LIB]),
            record("cmake-package-version", "ncursestw", "6.5.20240427", &[LIB]),
            c.clone(),
        ];
        assert_eq!(verdicts(&one_of_two), [Verdict::Merge]);
    }

    #[test]
    fn s1645_what_is_not_a_finding() {
        let c = curated("ncurses", "6.6.20251230", LIB);
        // The record does not claim the file.
        assert!(verdicts(&[record("pkg-config", "ncursesw", "6.6.20251230", &["/t/lib/other.so"]), c.clone()]).is_empty());
        // Another reader's mechanism is not a record.
        assert!(verdicts(&[record("cmake-fetchcontent-git", "ncursesw", "6.6.20251230", &[LIB]), c.clone()]).is_empty());
        // Equal PURLs already merge; nothing to decide.
        assert!(verdicts(&[record("pkg-config", "ncurses", "6.6.20251230", &[LIB]), c.clone()]).is_empty());
        // A record without a curated entry on the file.
        assert!(verdicts(&[record("pkg-config", "ncursesw", "6.6.20251230", &[LIB])]).is_empty());
    }

    #[test]
    fn s1645_merge_rewrites_the_pair_and_its_edges() {
        let mut formw = record("pkg-config", "formw", "6.6.20251230", &["/t/lib/libformw.so.6"]);
        formw.depends = vec!["pkg:generic/ncursesw@6.6.20251230".into()];
        let mut e = vec![
            record("pkg-config", "ncursesw", "6.6.20251230", &[LIB]),
            formw,
            curated("ncurses", "6.6.20251230", LIB),
        ];
        assert_eq!(reconcile(&mut e, true, crate::scan_fs::binary::identity::embedded()), 0, "log-only rewrites nothing");
        assert_eq!(e[0].purl.as_str(), "pkg:generic/ncursesw@6.6.20251230");
        assert_eq!(reconcile(&mut e, false, crate::scan_fs::binary::identity::embedded()), 1);
        assert_eq!(e[0].purl.as_str(), "pkg:generic/ncurses@6.6.20251230");
        assert_eq!(e[0].name, "ncurses");
        assert_eq!(e[2].purl, e[0].purl);
        assert_eq!(e[1].depends, ["pkg:generic/ncurses@6.6.20251230"]);
    }

    #[test]
    fn s1645_a_prefix_merge_takes_the_record_version() {
        let file = "/t/lib/libexpat.so.1";
        let mut e = vec![record("pkg-config", "expat", "2.7.5.1", &[file]), curated("expat", "2.7.5", file)];
        assert_eq!(reconcile(&mut e, false, crate::scan_fs::binary::identity::embedded()), 1);
        assert_eq!(e[1].purl.as_str(), "pkg:generic/expat@2.7.5.1");
        assert_eq!(e[1].version, "2.7.5.1");
        assert_eq!(e[0].purl, e[1].purl);
    }

    #[test]
    fn s1645_no_rewrite_without_merge() {
        let c = curated("ncurses", "6.6.20251230", LIB);
        for r in [
            record("pkg-config", "ncursesw", "6.5.20240427", &[LIB]),
            record("pkg-config", "waybill-fixture-foo", "6.6.20251230", &[LIB]),
        ] {
            let before = r.purl.clone();
            let mut e = vec![r, c.clone()];
            assert_eq!(reconcile(&mut e, false, crate::scan_fs::binary::identity::embedded()), 0);
            assert_eq!(e[0].purl, before);
            assert_eq!(e[1].purl.as_str(), "pkg:generic/ncurses@6.6.20251230");
        }
        let mut two = vec![
            record("pkg-config", "ncursesw", "6.6.20251230", &[LIB]),
            record("cmake-package-version", "ncursestw", "6.6.20251230", &[LIB]),
            c.clone(),
        ];
        assert_eq!(reconcile(&mut two, false, crate::scan_fs::binary::identity::embedded()), 0, "ambiguous");
    }

    #[test]
    fn s1645_census_json() {
        let e = [record("pkg-config", "ncursesw", "6.6.20251230", &[LIB]), curated("ncurses", "6.6.20251230", LIB)];
        let f = findings(&e, crate::scan_fs::binary::identity::embedded());
        let j = f[0].to_json(&e);
        for needle in [
            r#""curated":{"library":"ncurses","version":"6.6.20251230"}"#,
            r#""file":"/t/lib/libncursesw.so.6""#,
            r#""mechanism":"pkg-config""#,
            r#""name":"ncursesw""#,
            r#""name_qualifies":true"#,
            r#""version_agrees":true"#,
            r#""verdict":"merge""#,
        ] {
            assert!(j.contains(needle), "{needle} not in {j}");
        }
    }

    // ---------------------------------------------------------------- spec 1685

    const BLKID: &str = "/t/lib/libwaybill-fixture_blkid.so.1";

    fn fingerprint(library: &str, file: &str) -> PackageDbEntry {
        let mut e = entry(&format!("pkg:generic/{library}"), library, "", file);
        e.evidence_kind = Some(FINGERPRINT_EVIDENCE);
        e
    }

    fn catalog() -> &'static crate::scan_fs::binary::identity::IdentityCatalog {
        crate::scan_fs::binary::identity::embedded()
    }

    fn purls(entries: &[PackageDbEntry]) -> Vec<&str> {
        entries.iter().map(|e| e.purl.as_str()).collect()
    }

    #[test]
    fn s1685_reconcile_merge_takes_the_records_identity() {
        let mut v = vec![record("pkg-config", "blkid", "2.42.1", &[BLKID]), fingerprint("libblkid", BLKID)];
        let out = reconcile_fingerprints(&mut v, catalog());
        assert_eq!(out, FingerprintOutcome { merged: 1, ..Default::default() });
        assert_eq!(purls(&v), ["pkg:generic/blkid@2.42.1", "pkg:generic/blkid@2.42.1"]);
        assert_eq!((v[1].name.as_str(), v[1].version.as_str()), ("blkid", "2.42.1"));
        assert!(!v[0].extra_annotations.contains_key(RECORD_DECLARED_NAME));
    }

    #[test]
    fn s1685_reconcile_renamed_record_takes_the_library_name() {
        let mut v = vec![
            record("pkg-config", "waybill-fixture_blkid", "2.42.1", &[BLKID]),
            fingerprint("libblkid", BLKID),
        ];
        let mut user = entry("pkg:generic/app@1", "app", "1", "/t/bin/app");
        user.depends = vec!["pkg:generic/waybill-fixture_blkid@2.42.1".into()];
        v.push(user);
        let out = reconcile_fingerprints(&mut v, catalog());
        assert_eq!(out, FingerprintOutcome { renamed: 1, ..Default::default() });
        assert_eq!(purls(&v)[..2], ["pkg:generic/libblkid@2.42.1", "pkg:generic/libblkid@2.42.1"]);
        assert_eq!(v[0].name, "libblkid");
        assert_eq!(v[0].extra_annotations.get(RECORD_DECLARED_NAME), Some(&serde_json::json!("waybill-fixture_blkid")));
        assert_eq!(v[2].depends, ["pkg:generic/libblkid@2.42.1"]);
    }

    #[test]
    fn s1685_reconcile_record_of_several_files_is_not_renamed() {
        let other = "/t/lib/libwaybill-fixture_other.so.1";
        let mut v = vec![
            record("pkg-config", "waybill-fixture_pkg", "1.0", &[BLKID, other]),
            fingerprint("libblkid", BLKID),
        ];
        let out = reconcile_fingerprints(&mut v, catalog());
        assert_eq!(out, FingerprintOutcome { name_unrelated: 1, ..Default::default() });
        assert_eq!(purls(&v), ["pkg:generic/waybill-fixture_pkg@1.0", "pkg:generic/libblkid"]);
        assert!(!v[0].extra_annotations.contains_key(RECORD_DECLARED_NAME));
    }

    #[test]
    fn s1685_reconcile_two_unrelated_records_are_name_unrelated() {
        let mut v = vec![
            record("pkg-config", "waybill-fixture_a", "1.0", &[BLKID]),
            record("cmake-package-version", "waybill-fixture_b", "1.0", &[BLKID]),
            fingerprint("libblkid", BLKID),
        ];
        assert_eq!(reconcile_fingerprints(&mut v, catalog()), FingerprintOutcome { name_unrelated: 1, ..Default::default() });
        assert_eq!(v[2].purl.as_str(), "pkg:generic/libblkid");
    }

    #[test]
    fn s1685_reconcile_two_qualifying_records_are_ambiguous() {
        let mut v = vec![
            record("pkg-config", "blkid", "2.42.1", &[BLKID]),
            record("cmake-package-version", "blkid", "2.41", &[BLKID]),
            fingerprint("libblkid", BLKID),
        ];
        assert_eq!(reconcile_fingerprints(&mut v, catalog()), FingerprintOutcome { ambiguous: 1, ..Default::default() });
        assert_eq!(v[2].purl.as_str(), "pkg:generic/libblkid");
    }

    #[test]
    fn s1685_reconcile_without_a_record_changes_nothing() {
        let mut v = vec![fingerprint("libblkid", BLKID), record("pkg-config", "blkid", "2.42.1", &["/t/lib/elsewhere.so"])];
        assert_eq!(reconcile_fingerprints(&mut v, catalog()), FingerprintOutcome::default());
        assert_eq!(v[0].purl.as_str(), "pkg:generic/libblkid");
    }

    /// Spec 1965 (research R7): every symbol-identified library reconciles
    /// as the bundled ones did, so a zlib match renames the one record that
    /// lists only its file; a curated entry (with a version) is untouched.
    #[test]
    fn s1965_reconcile_applies_to_every_symbol_library() {
        let mut zlib = fingerprint("zlib", BLKID);
        zlib.purl = Purl::new("pkg:generic/zlib").unwrap();
        let mut v = vec![record("pkg-config", "waybill-fixture_z", "1.0", &[BLKID]), zlib, curated("liblzma", "5.8.1", BLKID)];
        assert_eq!(reconcile_fingerprints(&mut v, catalog()), FingerprintOutcome { renamed: 1, ..Default::default() });
        assert_eq!(purls(&v), ["pkg:generic/zlib@1.0", "pkg:generic/zlib@1.0", "pkg:generic/liblzma@5.8.1"]);
    }

    /// Spec 1965 (census, T039): a record under a name two libraries list
    /// (`libssl`: OpenSSL and LibreSSL) neither takes the match nor is
    /// renamed, even when it is the only record and lists only this file.
    #[test]
    fn s1965_a_shared_name_joins_neither() {
        assert!(catalog().shares_name("libssl"), "CONTROL: the embedded data lists libssl for two libraries");
        assert!(!catalog().shares_name("sqlite3"));
        let mut v = vec![record("pkg-config", "libssl", "3.5.10", &[BLKID]), fingerprint("openssl", BLKID)];
        assert_eq!(reconcile_fingerprints(&mut v, catalog()), FingerprintOutcome { ambiguous: 1, ..Default::default() });
        assert_eq!(purls(&v), ["pkg:generic/libssl@3.5.10", "pkg:generic/openssl"]);
        assert!(!v[0].extra_annotations.contains_key(RECORD_DECLARED_NAME));
        // A name only one library lists still joins.
        let mut v = vec![record("pkg-config", "sqlite3", "3.54.1", &[BLKID]), fingerprint("sqlite", BLKID)];
        assert_eq!(reconcile_fingerprints(&mut v, catalog()), FingerprintOutcome { merged: 1, ..Default::default() });
        assert_eq!(purls(&v), ["pkg:generic/sqlite3@3.54.1", "pkg:generic/sqlite3@3.54.1"]);
    }

    /// Spec 1966 (FR-007): joining a versioned record drops the symbols'
    /// range; a versionless record keeps it.
    #[test]
    fn s1966_a_versioned_record_drops_the_range() {
        use crate::scan_fs::binary::symbol_match::VERSION_RANGE_KEY;
        let ranged = || {
            let mut f = fingerprint("sqlite", BLKID);
            f.extra_annotations.insert(VERSION_RANGE_KEY.to_string(), serde_json::json!({"evidence": "e", "range": "vers:generic/<3.0.0"}));
            f
        };
        let mut v = vec![record("pkg-config", "sqlite3", "3.54.1", &[BLKID]), ranged()];
        reconcile_fingerprints(&mut v, catalog());
        assert!(!v[1].extra_annotations.contains_key(VERSION_RANGE_KEY), "the record's version stands");
        let mut v = vec![record("pkg-config", "sqlite3", "", &[BLKID]), ranged()];
        reconcile_fingerprints(&mut v, catalog());
        assert!(v[1].extra_annotations.contains_key(VERSION_RANGE_KEY), "a versionless record keeps the range");
    }

    /// Spec 1965: a slug with no symbol sets is not reconciled.
    #[test]
    fn s1965_reconcile_ignores_a_library_with_no_sets() {
        let mut v = vec![record("pkg-config", "waybill-fixture_z", "1.0", &[BLKID]), fingerprint("waybill-fixture-none", BLKID)];
        assert_eq!(reconcile_fingerprints(&mut v, catalog()), FingerprintOutcome::default());
    }
}
