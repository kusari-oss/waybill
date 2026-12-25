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
    /// Spec 1693: with [`Reason::InputUnavailable`], the cataloger whose
    /// results this one ran without. `None` for every other reason.
    pub(crate) input: Option<&'static str>,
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
    all.sort_by(|a, b| {
        (a.cataloger, a.reason.wire(), &a.file, a.input).cmp(&(b.cataloger, b.reason.wire(), &b.file, b.input))
    });
    all.dedup_by(|a, b| (a.cataloger, a.reason, &a.file, a.input) == (b.cataloger, b.reason, &b.file, b.input));
    all
}

/// The value of row C255 `waybill:cataloger-failures`: a JSON array of
/// `{"cataloger","reason","file"?,"input"?}`, ordered by cataloger, reason,
/// file, input; identical records once. `None` when no cataloger failed.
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
            if let Some(input) = f.input {
                record.insert("input".to_string(), input.into());
            }
            serde_json::Value::Object(record)
        })
        .collect();
    Some(serde_json::Value::Array(values).to_string())
}

/// What a record says happened to its cataloger's results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Loss {
    /// Not in the document, because of input waybill does not support.
    KnownGap,
    /// Not in the document, and what was lost is unknown.
    Failure,
    /// In the document, produced without an input (spec 1693).
    InputUnavailable,
    /// Not in the document because the operator chose not to run it (spec
    /// 1703). A known gap in completeness, never a loss: nothing failed,
    /// and the operator knows what was not looked for.
    Chosen,
    /// In the document, produced without a deselected cataloger's output.
    /// Lowers nothing on its own account (spec 1703, FR-009).
    InputChosen,
    /// Spec 1994 (#1864): in the document, but part of an input the
    /// cataloger read is not.
    Partial,
    /// Spec 2004 (#2040): the cataloger ran, and a file it reads was under a
    /// directory the skip set did not enter. A known gap, as `Chosen` is,
    /// but the scan's default chose it, not the operator.
    Skipped,
}

impl Loss {
    pub(crate) fn of(reason: Reason) -> Self {
        match reason {
            Reason::UnsupportedLockfileVersion | Reason::UnsupportedDatabaseFormat | Reason::LockfileNotRead => Loss::KnownGap,
            Reason::UndeclaredFact | Reason::RegistrationFailed | Reason::UnreadableInput | Reason::PassFailed => {
                Loss::Failure
            }
            Reason::InputUnavailable => Loss::InputUnavailable,
            Reason::Deselected => Loss::Chosen,
            Reason::InputDeselected => Loss::InputChosen,
            Reason::UnreadableEntry
            | Reason::IterationIncomplete
            | Reason::WalUnread
            | Reason::RenderFailed
            | Reason::LimitReached => Loss::Partial,
            Reason::DirectorySkipped => Loss::Skipped,
        }
    }
}

fn of_kind(failures: &[CatalogFailure], loss: Loss) -> impl Iterator<Item = &CatalogFailure> {
    failures.iter().filter(move |f| Loss::of(f.reason) == loss)
}

/// The catalogers with a record of this kind: sorted, each once.
pub(crate) fn catalogers_of(failures: &[CatalogFailure], loss: Loss) -> Vec<String> {
    let set: std::collections::BTreeSet<&str> = of_kind(failures, loss).map(|f| f.cataloger).collect();
    set.into_iter().map(str::to_string).collect()
}

/// The ecosystems those catalogers cover, sorted, each once.
pub(crate) fn ecosystems_of(failures: &[CatalogFailure], loss: Loss) -> Vec<String> {
    let set: std::collections::BTreeSet<&str> =
        of_kind(failures, loss).flat_map(|f| f.ecosystems.iter().copied()).collect();
    set.into_iter().map(str::to_string).collect()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Spec 1994 (#1864): every partial-loss constant is a partial loss,
    /// so `with_partial_loss` can never record a whole one.
    #[test]
    fn s1994_each_partial_loss_is_partial() {
        use crate::scan_fs::catalog::PartialLoss;
        for (loss, wire) in [
            (PartialLoss::UNREADABLE_ENTRY, "unreadable-entry"),
            (PartialLoss::ITERATION_INCOMPLETE, "iteration-incomplete"),
            (PartialLoss::WAL_UNREAD, "wal-unread"),
            (PartialLoss::RENDER_FAILED, "render-failed"),
            (PartialLoss::LIMIT_REACHED, "limit-reached"),
        ] {
            assert_eq!(Loss::of(loss.reason()), Loss::Partial, "{wire}");
            assert_eq!(loss.reason().wire(), wire);
        }
    }

    fn failure(cataloger: &'static str, reason: Reason, file: Option<&str>) -> CatalogFailure {
        CatalogFailure { cataloger, reason, file: file.map(str::to_string), input: None, ecosystems: vec!["npm"] }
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
        assert_eq!(catalogers_of(&all, Loss::Failure), ["cargo"]);
        assert_eq!(catalogers_of(&all, Loss::KnownGap), ["npm"]);
        assert_eq!(ecosystems_of(&all, Loss::KnownGap), ["npm"]);
        assert!(catalogers_of(&all, Loss::InputUnavailable).is_empty());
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

    /// Spec 1693: a cataloger that ran without an input is neither a known
    /// gap nor a failure, and its record names the producer.
    #[test]
    fn an_unavailable_input_names_its_producer_and_is_its_own_kind() {
        let ran_without = CatalogFailure {
            cataloger: "cmake",
            reason: Reason::InputUnavailable,
            file: None,
            input: Some("git-submodule"),
            ecosystems: vec!["generic", "github"],
        };
        let all = [ran_without.clone(), failure("git-submodule", Reason::RegistrationFailed, None), ran_without];
        assert_eq!(
            wire(&all).unwrap(),
            r#"[{"cataloger":"cmake","input":"git-submodule","reason":"input-unavailable"},{"cataloger":"git-submodule","reason":"registration-failed"}]"#
        );
        assert_eq!(catalogers_of(&all, Loss::InputUnavailable), ["cmake"]);
        assert_eq!(ecosystems_of(&all, Loss::InputUnavailable), ["generic", "github"]);
        assert_eq!(catalogers_of(&all, Loss::Failure), ["git-submodule"]);
        assert!(catalogers_of(&all, Loss::KnownGap).is_empty());
    }

    /// FR-007: nothing absolute, and nothing of the message, in the row.
    #[test]
    fn the_row_never_holds_an_absolute_path() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::write(root.join("package-lock.json"), "{}").unwrap();
        let file = relative_file(&root, &root.join("package-lock.json"));
        let row = wire(&[CatalogFailure { cataloger: "npm", reason: Reason::UnsupportedLockfileVersion, file, input: None, ecosystems: vec![] }]).unwrap();
        assert!(!row.contains(root.to_str().unwrap()), "{row}");
        assert!(row.contains(r#""file":"package-lock.json""#), "{row}");
    }
}
