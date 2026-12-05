//! Catalogers whose results are missing from the document (spec 1692).
//!
//! A failure is recorded for every recoverable loss of a cataloger's whole
//! output: a returned error, an output discarded for an undeclared fact,
//! and a registration that could not be built. A fatal error never becomes
//! one, because it leaves no document.
//!
//! The record names the cataloger, the reason and, when the error was
//! about a file, that file's path relative to the scan root. It never
//! carries the error's message or an absolute path (FR-007).

use std::path::Path;

use super::Reason;

/// Row C255: the catalogers whose results are not in the document.
pub(crate) const ANN_CATALOGER_FAILURES: &str = "waybill:cataloger-failures";

/// One cataloger's results are not in the document.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CatalogFailure {
    pub(crate) cataloger: &'static str,
    pub(crate) reason: Reason,
    /// Relative to the scan root, `/`-separated; `<archive>!/<member>`
    /// once merged out of an opened archive.
    pub(crate) file: Option<String>,
    /// The PURL types the cataloger covers. Not emitted in the row; it is
    /// what the completeness claims are withheld for.
    pub(crate) ecosystems: Vec<&'static str>,
}

/// `path` relative to the scan root, or `None` when it is not under it.
/// The root is tried as given and then canonicalised, because a reader may
/// hold either form.
pub(crate) fn relative_file(root: &Path, path: &Path) -> Option<String> {
    let stripped = path.strip_prefix(root).ok().map(Path::to_path_buf).or_else(|| {
        let real_root = std::fs::canonicalize(root).ok()?;
        if let Ok(rest) = path.strip_prefix(&real_root) {
            return Some(rest.to_path_buf());
        }
        let real_path = std::fs::canonicalize(path).ok()?;
        real_path.strip_prefix(&real_root).ok().map(Path::to_path_buf)
    })?;
    let parts: Vec<String> = stripped
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn sorted(failures: &[CatalogFailure]) -> Vec<&CatalogFailure> {
    let mut all: Vec<&CatalogFailure> = failures.iter().collect();
    all.sort_by(|a, b| (a.cataloger, a.reason.wire(), &a.file).cmp(&(b.cataloger, b.reason.wire(), &b.file)));
    all.dedup_by(|a, b| (a.cataloger, a.reason, &a.file) == (b.cataloger, b.reason, &b.file));
    all
}

/// The value of row C255 `waybill:cataloger-failures`: a JSON array of
/// `{"cataloger","reason","file"?}`, ordered by cataloger, reason, file,
/// identical records once. `None` when no cataloger failed.
pub(crate) fn wire(failures: &[CatalogFailure]) -> Option<String> {
    if failures.is_empty() {
        return None;
    }
    let values: Vec<serde_json::Value> = sorted(failures)
        .into_iter()
        .map(|f| {
            let mut record = serde_json::Map::new();
            record.insert("cataloger".to_string(), f.cataloger.into());
            record.insert("reason".to_string(), f.reason.wire().into());
            if let Some(file) = &f.file {
                record.insert("file".to_string(), file.as_str().into());
            }
            serde_json::Value::Object(record)
        })
        .collect();
    Some(serde_json::Value::Array(values).to_string())
}

/// The records that are known gaps (`known_gap`), or the failures.
fn of_kind(failures: &[CatalogFailure], known_gap: bool) -> impl Iterator<Item = &CatalogFailure> {
    failures.iter().filter(move |f| f.reason.is_known_gap() == known_gap)
}

/// The catalogers lost to a known gap, or to a failure: sorted, each once.
pub(crate) fn catalogers_of(failures: &[CatalogFailure], known_gap: bool) -> Vec<String> {
    let set: std::collections::BTreeSet<&str> = of_kind(failures, known_gap).map(|f| f.cataloger).collect();
    set.into_iter().map(str::to_string).collect()
}

/// The ecosystems those catalogers cover, sorted, each once.
pub(crate) fn ecosystems_of(failures: &[CatalogFailure], known_gap: bool) -> Vec<String> {
    let set: std::collections::BTreeSet<&str> =
        of_kind(failures, known_gap).flat_map(|f| f.ecosystems.iter().copied()).collect();
    set.into_iter().map(str::to_string).collect()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn failure(cataloger: &'static str, reason: Reason, file: Option<&str>) -> CatalogFailure {
        CatalogFailure { cataloger, reason, file: file.map(str::to_string), ecosystems: vec!["npm"] }
    }

    #[test]
    fn no_failure_is_no_row() {
        assert_eq!(wire(&[]), None);
    }

    #[test]
    fn records_are_ordered_and_identical_ones_collapse() {
        let all = [
            failure("npm", Reason::UnsupportedLockfileVersion, Some("b/package-lock.json")),
            failure("cargo", Reason::RegistrationFailed, None),
            failure("npm", Reason::UnsupportedLockfileVersion, Some("a/package-lock.json")),
            failure("npm", Reason::UnsupportedLockfileVersion, Some("a/package-lock.json")),
        ];
        assert_eq!(
            wire(&all).unwrap(),
            r#"[{"cataloger":"cargo","reason":"registration-failed"},{"cataloger":"npm","file":"a/package-lock.json","reason":"unsupported-lockfile-version"},{"cataloger":"npm","file":"b/package-lock.json","reason":"unsupported-lockfile-version"}]"#
        );
        // A registration failure is a failure; an unsupported lockfile is a known gap.
        assert_eq!(catalogers_of(&all, false), ["cargo"]);
        assert_eq!(catalogers_of(&all, true), ["npm"]);
        assert_eq!(ecosystems_of(&all, true), ["npm"]);
    }

    #[test]
    fn a_file_is_relative_to_the_root_in_either_form() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("waybill-fixture-root");
        std::fs::create_dir_all(root.join("web")).unwrap();
        std::fs::write(root.join("web/package-lock.json"), "{}").unwrap();
        let real = std::fs::canonicalize(&root).unwrap();
        for (r, p) in [(&root, root.join("web/package-lock.json")), (&root, real.join("web/package-lock.json")), (&real, root.join("web/package-lock.json"))] {
            assert_eq!(relative_file(r, &p).as_deref(), Some("web/package-lock.json"));
        }
    }

    #[test]
    fn a_file_outside_the_root_is_not_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("waybill-fixture-root");
        std::fs::create_dir_all(&root).unwrap();
        let outside = dir.path().join("elsewhere/package-lock.json");
        assert_eq!(relative_file(&root, &outside), None);
        assert_eq!(relative_file(&root, &root), None);
    }

    /// FR-007: nothing absolute, and nothing of the message, in the row.
    #[test]
    fn the_row_never_holds_an_absolute_path() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::write(root.join("package-lock.json"), "{}").unwrap();
        let file = relative_file(&root, &root.join("package-lock.json"));
        let row = wire(&[CatalogFailure { cataloger: "npm", reason: Reason::UnsupportedLockfileVersion, file, ecosystems: vec![] }]).unwrap();
        assert!(!row.contains(root.to_str().unwrap()), "{row}");
        assert!(row.contains(r#""file":"package-lock.json""#), "{row}");
    }
}
