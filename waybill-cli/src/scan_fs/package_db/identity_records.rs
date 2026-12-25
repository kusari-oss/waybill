//! Spec 1978: the two document records that say what a scan could not name
//! (contracts/records.md).
//!
//! - **C341 `waybill:unnamed-declarations`:** one list, shared by every
//!   reader, of declarations no rule could name (a requirements line whose
//!   target is no project, a Gradle coordinate whose group is an unresolved
//!   variable). The declaration gives no component; the document says so.
//! - **C342 `waybill:template-manifests`:** the template manifests set aside
//!   (names holding `{{…}}` or `<%…%>`), with the lockfiles dropped with them.

use std::path::Path;

use crate::scan_fs::catalog::facts::{Across, DocumentFact, FactDecl, Row, Rule};

/// C341's key.
pub(crate) const UNNAMED_DECLARATIONS_KEY: &str = "waybill:unnamed-declarations";
/// C342's key.
pub(crate) const TEMPLATE_MANIFESTS_KEY: &str = "waybill:template-manifests";

/// Why a declaration could not be named (C341 `reason`, closed).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum UnnamedReason {
    /// A path requirement whose target under the scan root has no
    /// `pyproject.toml` the pip reader can read.
    PathNotAProject,
    /// A path requirement whose target is outside the scan root (never read).
    PathOutsideScanRoot,
    /// An unnamed URL requirement whose file name is no wheel or sdist.
    UrlNotADistribution,
    /// A Gradle coordinate whose group or artifact is a variable with no
    /// literal definition.
    GradleVariableUnresolved,
    /// Spec 1981: a Gradle dependency argument that is not a quoted
    /// coordinate, a map entry or a project/file/platform call (e.g. string
    /// concatenation), so it was not read.
    GradleNotationUnread,
    /// Spec 1981: a Maven dependency whose group or artifact keeps a `${…}`
    /// placeholder after expansion.
    MavenPlaceholderUnresolved,
    /// Spec 1981: a `conan.lock` in a format other than `0.5`.
    ConanLockUnsupported,
    /// Spec 1986 (US2): a `Cargo.toml` dependency no `Cargo.lock` in the
    /// scan root resolves, so the reader emitted no component for it.
    CargoLockAbsent,
    /// Spec 1986 (US2): a `Gemfile` (or gemspec runtime) dependency with no
    /// sibling `Gemfile.lock`.
    GemLockAbsent,
    /// Spec 1986 (US2): a `Package.swift` dependency with no sibling
    /// `Package.resolved`.
    SwiftResolvedAbsent,
    /// Spec 1993 (#2109): a Helm template image reference holding a
    /// template expression, so it names no image until rendered.
    HelmImageTemplated,
    /// Spec 1993 (#2107): a `Chart.yaml` dependency entry that cannot be
    /// read (no `name`, or not a mapping); the rest of the chart is read.
    HelmDependencyUnreadable,
    /// Spec 2005 (#2156): a declaration whose name or coordinate cannot be a
    /// package URL, so the reader (named) emitted nothing for it.
    NameNotAPurl { reader: &'static str },
    /// Spec 2007 (#2156): a declaration in a form the reader (named) does not
    /// read, such as a git-sourced stack extra-dep or a `libs.` alias with
    /// no catalog, so it emitted nothing for it.
    FormNotRead { reader: &'static str },
}

impl UnnamedReason {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::PathNotAProject => "path-not-a-project",
            Self::PathOutsideScanRoot => "path-outside-scan-root",
            Self::UrlNotADistribution => "url-not-a-distribution",
            Self::GradleVariableUnresolved => "gradle-variable-unresolved",
            Self::GradleNotationUnread => "gradle-notation-unread",
            Self::MavenPlaceholderUnresolved => "maven-placeholder-unresolved",
            Self::ConanLockUnsupported => "conan-lock-unsupported",
            Self::CargoLockAbsent => "cargo-lock-absent",
            Self::GemLockAbsent => "gem-lock-absent",
            Self::SwiftResolvedAbsent => "swift-resolved-absent",
            Self::HelmImageTemplated => "helm-image-templated",
            Self::HelmDependencyUnreadable => "helm-dependency-unreadable",
            Self::NameNotAPurl { .. } => "name-not-a-purl",
            Self::FormNotRead { .. } => "form-not-read",
        }
    }

    /// Spec 1981 (FR-014): the reader whose `declarations-unread` count this
    /// reason adds to. Spec 1984 (#2093): every reason has one, pip's
    /// included, so C104/C105 and C341 agree for every reader. pip's were
    /// left out (spec 1981, research R6), and a document said `complete`
    /// while listing requirements it could not name.
    pub(crate) fn unread_reader(self) -> Option<&'static str> {
        match self {
            Self::GradleVariableUnresolved | Self::GradleNotationUnread => Some("gradle"),
            Self::MavenPlaceholderUnresolved => Some("maven"),
            Self::ConanLockUnsupported => Some("conan"),
            Self::PathNotAProject | Self::PathOutsideScanRoot | Self::UrlNotADistribution => Some("pip"),
            Self::CargoLockAbsent => Some("cargo"),
            Self::GemLockAbsent => Some("gem"),
            Self::SwiftResolvedAbsent => Some("swift"),
            Self::HelmImageTemplated | Self::HelmDependencyUnreadable => Some("helm"),
            Self::NameNotAPurl { reader } | Self::FormNotRead { reader } => Some(reader),
        }
    }
}

/// Spec 1981 (FR-014): the C341 records that count as declarations not read,
/// as `(reader, count)` for graph completeness's `declarations-unread`.
pub(crate) fn unread_declaration_counts(records: Option<&Vec<UnnamedDeclaration>>) -> Vec<(&'static str, usize)> {
    let mut counts: std::collections::BTreeMap<&'static str, usize> = std::collections::BTreeMap::new();
    for r in records.into_iter().flatten() {
        if let Some(reader) = r.reason.unread_reader() {
            *counts.entry(reader).or_default() += 1;
        }
    }
    counts.into_iter().collect()
}

/// One declaration no rule could name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct UnnamedDeclaration {
    /// The declaring file, scan-root-relative, `/`-separated.
    pub(crate) file: String,
    /// The declaration as written (one requirements line, one coordinate).
    pub(crate) declaration: String,
    pub(crate) reason: UnnamedReason,
}

/// Internal fact: each reader's unnamed declarations, concatenated in
/// dispatch order; `read_all` sorts them into [`UNNAMED_DECLARATIONS_DOC`].
pub(crate) static UNNAMED_DECLARATIONS: FactDecl<Vec<UnnamedDeclaration>> =
    FactDecl { id: "unnamed-declarations", rule: Rule::Combine(concat), to_json: None };

fn concat<T>(mut a: Vec<T>, b: Vec<T>) -> Vec<T> {
    a.extend(b);
    a
}

/// Spec 1978: C341, sorted and de-duplicated; absent when empty.
pub(crate) static UNNAMED_DECLARATIONS_DOC: DocumentFact<Vec<UnnamedDeclaration>> = DocumentFact {
    id: "unnamed-declarations",
    keys: &[UNNAMED_DECLARATIONS_KEY],
    rows: unnamed_rows,
    across: Across::Union(union_sorted),
    rebase: Some(rebase_unnamed),
};

#[allow(clippy::ptr_arg, reason = "DocumentFact::rows is fn(&T)")]
fn unnamed_rows(v: &Vec<UnnamedDeclaration>) -> Vec<Row> {
    if v.is_empty() {
        return Vec::new();
    }
    let items: Vec<serde_json::Value> = v
        .iter()
        .map(|d| serde_json::json!({"declaration": d.declaration, "file": d.file, "reason": d.reason.as_str()}))
        .collect();
    vec![Row::new(UNNAMED_DECLARATIONS_KEY, serde_json::Value::Array(items))]
}

#[allow(clippy::ptr_arg, reason = "Rebase is fn(&mut T, ..)")]
fn rebase_unnamed(v: &mut Vec<UnnamedDeclaration>, mount: &dyn Fn(&Path) -> std::path::PathBuf) {
    for d in v.iter_mut() {
        d.file = rebased(&d.file, mount);
    }
    v.sort();
    v.dedup();
}

/// One template manifest set aside (C342).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct TemplateManifest {
    /// The manifest, scan-root-relative, `/`-separated.
    pub(crate) file: String,
    /// The lockfiles of its ecosystem in its directory, dropped with it.
    pub(crate) lockfiles: Vec<String>,
    /// The marker found: `{{` or `<%`.
    pub(crate) marker: &'static str,
}

/// Spec 1978: C342, sorted by file; absent when empty.
pub(crate) static TEMPLATE_MANIFESTS_DOC: DocumentFact<Vec<TemplateManifest>> = DocumentFact {
    id: "template-manifests",
    keys: &[TEMPLATE_MANIFESTS_KEY],
    rows: template_rows,
    across: Across::Union(union_sorted),
    rebase: Some(rebase_templates),
};

#[allow(clippy::ptr_arg, reason = "DocumentFact::rows is fn(&T)")]
fn template_rows(v: &Vec<TemplateManifest>) -> Vec<Row> {
    if v.is_empty() {
        return Vec::new();
    }
    let items: Vec<serde_json::Value> = v
        .iter()
        .map(|t| serde_json::json!({"file": t.file, "lockfiles": t.lockfiles, "marker": t.marker}))
        .collect();
    vec![Row::new(TEMPLATE_MANIFESTS_KEY, serde_json::Value::Array(items))]
}

#[allow(clippy::ptr_arg, reason = "Rebase is fn(&mut T, ..)")]
fn rebase_templates(v: &mut Vec<TemplateManifest>, mount: &dyn Fn(&Path) -> std::path::PathBuf) {
    for t in v.iter_mut() {
        t.file = rebased(&t.file, mount);
        for l in t.lockfiles.iter_mut() {
            *l = rebased(l, mount);
        }
    }
    v.sort();
    v.dedup();
}

/// A member's root-relative path under the archive's mount, `/`-separated.
fn rebased(rel: &str, mount: &dyn Fn(&Path) -> std::path::PathBuf) -> String {
    crate::scan_fs::package_db::go_crypto::relative(&mount(Path::new(rel)), Path::new(""))
}

#[allow(clippy::ptr_arg, reason = "Across::Union is fn(&T, &T) -> T")]
fn union_sorted<T: Clone + Ord>(a: &Vec<T>, b: &Vec<T>) -> Vec<T> {
    let mut all: Vec<T> = a.iter().chain(b).cloned().collect();
    all.sort();
    all.dedup();
    all
}

/// Sorted and de-duplicated, as both records are written.
pub(crate) fn normalised<T: Ord>(mut v: Vec<T>) -> Vec<T> {
    v.sort();
    v.dedup();
    v
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn d(file: &str, decl: &str, reason: UnnamedReason) -> UnnamedDeclaration {
        UnnamedDeclaration { file: file.into(), declaration: decl.into(), reason }
    }

    #[test]
    fn s1978_rows_are_absent_when_empty_and_an_array_otherwise() {
        assert!(unnamed_rows(&Vec::new()).is_empty());
        assert!(template_rows(&Vec::new()).is_empty());
        let rows = unnamed_rows(&vec![d("requirements.txt", "./x", UnnamedReason::PathNotAProject)]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].key, UNNAMED_DECLARATIONS_KEY);
        assert_eq!(
            rows[0].value,
            serde_json::json!([{"declaration": "./x", "file": "requirements.txt", "reason": "path-not-a-project"}])
        );
    }

    #[test]
    fn s1978_each_reason_has_its_text() {
        for (r, s) in [
            (UnnamedReason::PathNotAProject, "path-not-a-project"),
            (UnnamedReason::PathOutsideScanRoot, "path-outside-scan-root"),
            (UnnamedReason::UrlNotADistribution, "url-not-a-distribution"),
            (UnnamedReason::GradleVariableUnresolved, "gradle-variable-unresolved"),
            (UnnamedReason::GradleNotationUnread, "gradle-notation-unread"),
            (UnnamedReason::MavenPlaceholderUnresolved, "maven-placeholder-unresolved"),
            (UnnamedReason::ConanLockUnsupported, "conan-lock-unsupported"),
            (UnnamedReason::CargoLockAbsent, "cargo-lock-absent"),
            (UnnamedReason::GemLockAbsent, "gem-lock-absent"),
            (UnnamedReason::SwiftResolvedAbsent, "swift-resolved-absent"),
            (UnnamedReason::HelmImageTemplated, "helm-image-templated"),
            (UnnamedReason::HelmDependencyUnreadable, "helm-dependency-unreadable"),
        ] {
            assert_eq!(r.as_str(), s);
            assert!(r.unread_reader().is_some(), "{s} is counted by declarations-unread");
        }
    }

    #[test]
    fn s1978_union_sorts_and_dedups() {
        let a = vec![d("b", "x", UnnamedReason::PathNotAProject), d("a", "x", UnnamedReason::PathNotAProject)];
        let b = vec![d("a", "x", UnnamedReason::PathNotAProject)];
        let u = union_sorted(&a, &b);
        assert_eq!(u.iter().map(|x| x.file.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }

    /// Spec 1984 (#2093, A5, A6): every C341 record counts under its reader,
    /// pip's three reasons included (spec 1981 left them out).
    #[test]
    fn spec1984_every_reason_is_counted() {
        let pip = vec![
            d("requirements.txt", "./x", UnnamedReason::PathNotAProject),
            d("requirements.txt", "../y", UnnamedReason::PathOutsideScanRoot),
            d("requirements.txt", "https://example.test/z", UnnamedReason::UrlNotADistribution),
        ];
        assert_eq!(unread_declaration_counts(Some(&pip)), vec![("pip", 3)]);
        let mut all = pip;
        all.push(d("svc/build.gradle", "'g:a:' + v", UnnamedReason::GradleNotationUnread));
        all.push(d("svc/build.gradle", "$g:a:1", UnnamedReason::GradleVariableUnresolved));
        all.push(d("pom.xml", "${x}:a", UnnamedReason::MavenPlaceholderUnresolved));
        all.push(d("conan.lock", "conan.lock version 0.4", UnnamedReason::ConanLockUnsupported));
        let mut counts = unread_declaration_counts(Some(&all));
        counts.sort();
        assert_eq!(counts, vec![("conan", 1), ("gradle", 2), ("maven", 1), ("pip", 3)]);
        // Spec 1986 (US2): the three lockless readers count under their own
        // names, which are also their package URL types.
        let lockless = vec![
            d("Cargo.toml", "serde = \"1.0\"", UnnamedReason::CargoLockAbsent),
            d("Gemfile", "gem 'rails'", UnnamedReason::GemLockAbsent),
            d("Package.swift", "https://github.com/a/b.git", UnnamedReason::SwiftResolvedAbsent),
        ];
        assert_eq!(unread_declaration_counts(Some(&lockless)), vec![("cargo", 1), ("gem", 1), ("swift", 1)]);
    }

}
