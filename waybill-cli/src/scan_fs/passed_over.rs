//! Spec 2004: what a `--path` scan passed over.
//!
//! - **#2040:** a file a reader reads, under a `build`, `dist`, `target` or
//!   `out` directory the shared skip set did not enter, is a C255
//!   `directory-skipped` entry naming that reader (D1, D2).
//! - **#2077:** an input no reader reads, in a directory the scan entered, is
//!   listed in C348 `waybill:inputs-without-reader` (D3).
//!
//! The files are collected during the shared walk ([`registration`]: its
//! `descend_into` opens the four names and the dot-directories the manifest
//! readers enter, with dispatch under them to this registration alone), and
//! classified after it ([`extract`]), and reach the catalog as the fact
//! [`FOUND`]. `pass:passed-over-inputs` then drops
//! every file a component lists as read. Contents are read only to tell a
//! packaging `setup.py` or a conda `environment.yml` from a file of the same
//! name that is neither; a symlinked file is not read or listed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::scan_fs::catalog::facts::{Across, DocumentFact, Row};
use crate::scan_fs::catalog::failures::CatalogFailure;
use crate::scan_fs::catalog::Reason;
use crate::scan_fs::package_db::project_roots::{should_skip_default_descent, LISTED_DOT_DIRECTORIES};

/// C348's key.
pub(crate) const INPUTS_WITHOUT_READER_KEY: &str = "waybill:inputs-without-reader";

/// The skip-set names whose contents may be source or output (D1). The rest
/// of the set holds installed or generated content by convention.
const AMBIGUOUS_SKIPPED: [&str; 4] = ["build", "dist", "target", "out"];

/// D7: the marks build tools leave at the top of a directory they write: a
/// CMake build tree's cache, and the cache-directory tag cargo writes in
/// `target/`. What is under one is output, not a project, and is not
/// looked into.
const BUILD_OUTPUT_MARKS: [&str; 2] = ["CMakeCache.txt", "CACHEDIR.TAG"];

fn is_build_output(dir: &Path) -> bool {
    BUILD_OUTPUT_MARKS.iter().any(|m| std::fs::symlink_metadata(dir.join(m)).is_ok_and(|md| md.file_type().is_file()))
}

/// One input no reader reads (C348).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct InputWithoutReader {
    pub(crate) kind: String,
    /// Scan-root-relative, `/`-separated.
    pub(crate) file: String,
}

/// Spec 2004: C348, sorted by kind then file; absent when empty.
pub(crate) static INPUTS_WITHOUT_READER_DOC: DocumentFact<Vec<InputWithoutReader>> = DocumentFact {
    id: "inputs-without-reader",
    keys: &[INPUTS_WITHOUT_READER_KEY],
    rows: inputs_rows,
    across: Across::Union(union_sorted),
    rebase: Some(rebase_inputs),
};

#[allow(clippy::ptr_arg, reason = "DocumentFact::rows is fn(&T)")]
fn inputs_rows(v: &Vec<InputWithoutReader>) -> Vec<Row> {
    if v.is_empty() {
        return Vec::new();
    }
    let items: Vec<serde_json::Value> =
        v.iter().map(|i| serde_json::json!({"file": i.file, "kind": i.kind})).collect();
    vec![Row::new(INPUTS_WITHOUT_READER_KEY, serde_json::Value::Array(items))]
}

#[allow(clippy::ptr_arg, reason = "Across::Union is fn(&T, &T) -> T")]
fn union_sorted(a: &Vec<InputWithoutReader>, b: &Vec<InputWithoutReader>) -> Vec<InputWithoutReader> {
    let mut v: Vec<InputWithoutReader> = a.iter().chain(b).cloned().collect();
    v.sort();
    v.dedup();
    v
}

#[allow(clippy::ptr_arg, reason = "Rebase is fn(&mut T, ..)")]
fn rebase_inputs(v: &mut Vec<InputWithoutReader>, mount: &dyn Fn(&Path) -> std::path::PathBuf) {
    for i in v.iter_mut() {
        i.file = crate::scan_fs::package_db::go_crypto::relative(&mount(Path::new(&i.file)), Path::new(""));
    }
    v.sort();
    v.dedup();
}

/// The kinds C348 holds, sorted and each once: the completeness detail.
pub(crate) fn kinds(records: Option<&Vec<InputWithoutReader>>) -> Vec<String> {
    let set: BTreeSet<&str> = records.into_iter().flatten().map(|i| i.kind.as_str()).collect();
    set.into_iter().map(str::to_string).collect()
}

/// The reader that reads a file of this name, by its C255 cataloger id.
/// Only the readers' own manifests and lockfiles: a file that only tells a
/// reader where to look is not listed.
fn reader_of(name: &str) -> Option<&'static str> {
    use crate::scan_fs::walk_registry::ReaderId as R;
    let id = match name {
        "package.json" | "package-lock.json" | "npm-shrinkwrap.json" | "yarn.lock" | "pnpm-lock.yaml" | "bun.lock" => R::NPM,
        "requirements.txt" | "pyproject.toml" | "uv.lock" | "poetry.lock" | "Pipfile.lock" | "setup.cfg" => R::PIP,
        "Cargo.toml" | "Cargo.lock" => R::CARGO,
        "go.mod" => R::GOLANG,
        "pom.xml" => R::MAVEN,
        "build.gradle" | "settings.gradle" | "gradle.lockfile" => R::GRADLE,
        "build.gradle.kts" | "settings.gradle.kts" => R::KOTLIN_DSL,
        "Gemfile" | "Gemfile.lock" => R::GEM,
        "composer.json" | "composer.lock" => R::COMPOSER,
        "mix.exs" | "mix.lock" => R::ELIXIR,
        "rebar.config" | "rebar.lock" => R::ERLANG,
        "pubspec.yaml" | "pubspec.lock" => R::DART,
        "Package.swift" | "Package.resolved" => R::SWIFT,
        "Podfile" | "Podfile.lock" => R::COCOAPODS,
        "build.sbt" => R::SCALA,
        "stack.yaml" | "cabal.project" | "package.yaml" => R::HASKELL,
        "CMakeLists.txt" => R::CMAKE,
        "conanfile.txt" | "conanfile.py" | "conan.lock" => R::CONAN,
        "vcpkg.json" => R::VCPKG,
        "Chart.yaml" => R::HELM,
        "MODULE.bazel" | "WORKSPACE" | "WORKSPACE.bazel" => R::BAZEL,
        "packages.config" | "packages.lock.json" => R::NUGET,
        _ if name.ends_with(".gemspec") => R::GEM,
        _ if name.ends_with(".cabal") => R::HASKELL,
        _ if name.ends_with(".csproj") || name.ends_with(".fsproj") || name.ends_with(".vbproj") => R::NUGET,
        _ => return None,
    };
    Some(id.as_str())
}

/// The kind of an input no reader reads, from its name and, for two names
/// that are also used for other things, its contents (D3).
fn kind_of(dir: &Path, name: &str) -> Option<String> {
    if let Some(eco) = crate::report::ecosystems::unsupported_markers().get(name) {
        // Nix has readers (declarations, `--nix-closure`).
        if eco == "nix" {
            return None;
        }
        // A `Pipfile.lock` is read; the Pipfile beside it adds nothing.
        if name == "Pipfile" && dir.join("Pipfile.lock").is_file() {
            return None;
        }
        return Some(eco.clone());
    }
    let kind = match name {
        "deno.lock" => "deno",
        "configure.ac" | "configure.in" => "autotools",
        "compose.yml" | "compose.yaml" => "compose",
        _ if name.starts_with("docker-compose") && (name.ends_with(".yml") || name.ends_with(".yaml")) => "compose",
        "setup.py" if imports_setuptools(&dir.join(name)) => "python-setuptools",
        "environment.yml" | "environment.yaml" if declares_conda_dependencies(&dir.join(name)) => "python-conda",
        _ => return None,
    };
    Some(kind.to_string())
}

/// The first 1 MiB of a regular file, as text; `None` for anything else.
fn head(path: &Path) -> Option<String> {
    use std::io::Read;
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_file() {
        return None;
    }
    let mut buf = Vec::new();
    std::fs::File::open(path).ok()?.take(1 << 20).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// A packaging `setup.py`: one that imports setuptools or distutils. A
/// module that happens to be named `setup.py` imports neither.
fn imports_setuptools(path: &Path) -> bool {
    head(path).is_some_and(|text| {
        text.lines().map(str::trim_start).any(|l| {
            ["import setuptools", "from setuptools", "import distutils", "from distutils"]
                .iter()
                .any(|p| l.strip_prefix(p).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '.', ','])))
        })
    })
}

/// A conda environment file: a top-level `dependencies:` key.
fn declares_conda_dependencies(path: &Path) -> bool {
    head(path).is_some_and(|text| text.lines().any(|l| l.trim_end() == "dependencies:" || l.starts_with("dependencies: ")))
}

/// Whether the manifest readers enter a directory of this name.
fn entered(name: &str) -> bool {
    !should_skip_default_descent(name) || LISTED_DOT_DIRECTORIES.iter().any(|d| d.eq_ignore_ascii_case(name))
}

/// What the walk found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PassedOver {
    /// `(cataloger, file)` under skipped directories, sorted.
    pub(crate) skipped: Vec<(&'static str, String)>,
    pub(crate) without_reader: Vec<InputWithoutReader>,
}

/// The file names this registration collects: every name [`reader_of`]
/// and [`kind_of`] can classify.
const COLLECTED: &[&str] = &[
    "**/package.json", "**/package-lock.json", "**/npm-shrinkwrap.json", "**/yarn.lock", "**/pnpm-lock.yaml",
    "**/bun.lock", "**/requirements.txt", "**/pyproject.toml", "**/uv.lock", "**/poetry.lock", "**/Pipfile.lock",
    "**/setup.cfg", "**/Cargo.toml", "**/Cargo.lock", "**/go.mod", "**/pom.xml", "**/build.gradle",
    "**/settings.gradle", "**/gradle.lockfile", "**/build.gradle.kts", "**/settings.gradle.kts", "**/Gemfile",
    "**/Gemfile.lock", "**/composer.json", "**/composer.lock", "**/mix.exs", "**/mix.lock", "**/rebar.config",
    "**/rebar.lock", "**/pubspec.yaml", "**/pubspec.lock", "**/Package.swift", "**/Package.resolved", "**/Podfile",
    "**/Podfile.lock", "**/build.sbt", "**/stack.yaml", "**/cabal.project", "**/package.yaml", "**/CMakeLists.txt",
    "**/conanfile.txt", "**/conanfile.py", "**/conan.lock", "**/vcpkg.json", "**/Chart.yaml", "**/MODULE.bazel",
    "**/WORKSPACE", "**/WORKSPACE.bazel", "**/packages.config", "**/packages.lock.json", "**/*.gemspec",
    "**/*.cabal", "**/*.csproj", "**/*.fsproj", "**/*.vbproj",
    // C348's kinds (`kind_of`); the no-reader table's names are added below.
    "**/deno.lock", "**/configure.ac", "**/configure.in", "**/compose.yml", "**/compose.yaml",
    "**/docker-compose*.yml", "**/docker-compose*.yaml", "**/setup.py", "**/environment.yml", "**/environment.yaml",
];

/// What the shared walk handed this registration.
#[derive(Default, Debug)]
pub(crate) struct Collected {
    files: Vec<std::path::PathBuf>,
}

fn on_file(path: &Path, ctx: &crate::scan_fs::walk_registry::SharedWalkerContext<'_>) {
    let Some(state) = ctx.state::<std::sync::Mutex<Collected>>(crate::scan_fs::walk_registry::ReaderId::PASSED_OVER)
    else {
        return;
    };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.files.push(path.to_path_buf());
}

/// The registration, for a `--path` scan's shared walk (D6). Not a
/// cataloger: it produces nothing a reader would, and `--catalogers` cannot
/// deselect it.
pub(crate) fn registration() -> anyhow::Result<crate::scan_fs::walk_registry::ReaderRegistration> {
    use crate::scan_fs::walk_registry::{globset_from_patterns, globset_from_patterns_case_insensitive, DescendRule};
    let mut patterns: Vec<String> = COLLECTED.iter().map(|s| s.to_string()).collect();
    patterns.extend(crate::report::ecosystems::unsupported_markers().keys().map(|m| format!("**/{m}")));
    let refs: Vec<&str> = patterns.iter().map(String::as_str).collect();
    let mut opened: Vec<&str> = AMBIGUOUS_SKIPPED.to_vec();
    opened.extend(LISTED_DOT_DIRECTORIES);
    Ok(crate::scan_fs::walk_registry::ReaderRegistration {
        reader_id: crate::scan_fs::walk_registry::ReaderId::PASSED_OVER,
        state: Some(std::sync::Arc::new(std::sync::Mutex::new(Collected::default()))),
        patterns: globset_from_patterns(&refs)?,
        on_file: Some(on_file),
        on_dir: None,
        descend_into: Some(DescendRule::from(globset_from_patterns_case_insensitive(&opened)?)),
    })
}

/// After the shared walk: classify what it collected. `registered` holds
/// the readers the walk ran; a file under a skipped directory whose reader
/// did not run is not listed (nothing passed over it).
pub(crate) fn extract(
    registration: &crate::scan_fs::walk_registry::ReaderRegistration,
    root: &Path,
    registered: &[crate::scan_fs::walk_registry::ReaderId],
) -> PassedOver {
    let files = registration
        .state
        .as_ref()
        .and_then(|s| s.downcast_ref::<std::sync::Mutex<Collected>>())
        .map(|m| std::mem::take(&mut match m.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        }.files))
        .unwrap_or_default();
    let ran: BTreeSet<&str> = registered.iter().map(|r| r.as_str()).collect();
    classify(root, files, &ran)
}

/// Sort each file into C255's or C348's list.
fn classify(root: &Path, files: Vec<std::path::PathBuf>, ran: &BTreeSet<&str>) -> PassedOver {
    let mut out = PassedOver::default();
    let mut marked: BTreeMap<std::path::PathBuf, bool> = BTreeMap::new();
    for path in files {
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if !meta.file_type().is_file() {
            continue;
        }
        let (Ok(rel), Some(name), Some(dir)) = (path.strip_prefix(root), path.file_name(), path.parent()) else {
            continue;
        };
        let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let name = name.to_string_lossy();
        let Some(first_skipped) = parts[..parts.len().saturating_sub(1)].iter().position(|c| !entered(c)) else {
            if let Some(kind) = kind_of(dir, &name) {
                out.without_reader.push(InputWithoutReader { kind, file: parts.join("/") });
            }
            continue;
        };
        // D7: under a build tree's mark, from the first skipped directory down.
        let output = (first_skipped..parts.len() - 1).any(|i| {
            let d = root.join(parts[..=i].join("/"));
            *marked.entry(d.clone()).or_insert_with(|| is_build_output(&d))
        });
        if output {
            continue;
        }
        if let Some(reader) = reader_of(&name).filter(|r| ran.contains(r)) {
            out.skipped.push((reader, parts.join("/")));
        }
    }
    out.skipped.sort();
    out.skipped.dedup();
    out.without_reader.sort();
    out.without_reader.dedup();
    out
}

/// Spec 2004: what the shared walk found, from [`extract`] into the catalog
/// (`CatalogOutputs::add_walk_output`), the same way a cataloger's facts
/// reach it. Internal: never serialised.
pub(crate) static FOUND: crate::scan_fs::catalog::facts::FactDecl<PassedOver> =
    crate::scan_fs::catalog::facts::FactDecl { id: "passed-over-found", rule: crate::scan_fs::catalog::facts::Rule::KeepFirst, to_json: None };

/// Spec 2004: [`FOUND`] in the scan's document facts, for
/// `pass:passed-over-inputs`. No row of its own; a member scan's is dropped
/// (its paths are the member's, and the parent records its own).
pub(crate) static FOUND_DOC: DocumentFact<PassedOver> = DocumentFact {
    id: "passed-over-found",
    keys: &[],
    rows: |_| Vec::new(),
    across: Across::Drop,
    rebase: None,
};

/// The pass's filter: what a component lists as a source file was read.
pub(crate) fn unread(found: &PassedOver, read: &BTreeSet<String>) -> PassedOver {
    PassedOver {
        skipped: found.skipped.iter().filter(|(_, f)| !read.contains(f)).cloned().collect(),
        without_reader: found.without_reader.iter().filter(|i| !read.contains(&i.file)).cloned().collect(),
    }
}

/// The C255 entries for the files under skipped directories.
pub(crate) fn skipped_failures(skipped: &[(&'static str, String)]) -> Vec<CatalogFailure> {
    let covers: BTreeMap<&str, Vec<&'static str>> = crate::scan_fs::catalog::builtin::ALL_CATALOGERS
        .iter()
        .map(|c| (c.id().as_str(), c.covers().to_vec()))
        .collect();
    skipped
        .iter()
        .map(|(cataloger, file)| CatalogFailure {
            cataloger,
            reason: Reason::DirectorySkipped,
            file: Some(file.clone()),
            input: None,
            ecosystems: covers.get(cataloger).cloned().unwrap_or_default(),
        })
        .collect()
}

/// The issue that tracks a reader for a kind, where one does (D5).
fn tracking_issue(kind: &str) -> Option<&'static str> {
    match kind {
        "deno" => Some("#2075"),
        "python-setuptools" => Some("#2076"),
        "python-pipenv" => Some("#2125"),
        "python-conda" => Some("#419"),
        _ => None,
    }
}

fn sample(files: &[&str]) -> String {
    let shown: Vec<&str> = files.iter().take(3).copied().collect();
    let more = files.len().saturating_sub(shown.len());
    if more == 0 { shown.join(", ") } else { format!("{} and {more} more", shown.join(", ")) }
}

/// D5: one WARN per kind and one for the skipped directories.
pub(crate) fn warn(found: &PassedOver) {
    if !found.skipped.is_empty() {
        let files: Vec<&str> = found.skipped.iter().map(|(_, f)| f.as_str()).collect();
        tracing::warn!(
            count = files.len(),
            files = %sample(&files),
            "files a reader reads are under build, dist, target or out directories the scan does not enter; \
             they are not read (C255 directory-skipped)"
        );
    }
    let mut by_kind: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for i in &found.without_reader {
        by_kind.entry(i.kind.as_str()).or_default().push(i.file.as_str());
    }
    for (kind, files) in by_kind {
        match tracking_issue(kind) {
            Some(issue) => tracing::warn!(kind, count = files.len(), files = %sample(&files), issue,
                "no reader reads these inputs; their dependencies are not in the document (C348)"),
            None => tracing::warn!(kind, count = files.len(), files = %sample(&files),
                "no reader reads these inputs; their dependencies are not in the document (C348)"),
        }
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) -> std::path::PathBuf {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        p
    }

    fn ran(ids: &[&'static str]) -> BTreeSet<&'static str> {
        ids.iter().copied().collect()
    }

    /// D1, D2, D7: files under the four names are named with their reader;
    /// under a CMake build tree or a cargo target directory they are output;
    /// a reader that did not run passes over nothing.
    #[test]
    fn s2004_skipped_files_are_named_with_their_reader() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        let mut files = Vec::new();
        for d in ["build", "dist", "out", "srv/target"] {
            files.push(write(r, &format!("{d}/app/package.json"), "{}"));
        }
        files.push(write(r, "build/x/Cargo.toml", ""));
        files.push(write(r, "build/app/README.md", ""));
        write(r, "out/cmake/CMakeCache.txt", "");
        files.push(write(r, "out/cmake/_deps/x-subbuild/CMakeLists.txt", ""));
        write(r, "target/CACHEDIR.TAG", "Signature: 8a477f597d28d172789f06886806bc55");
        files.push(write(r, "target/package/x-0.1.0/Cargo.toml", ""));
        let got = classify(r, files.clone(), &ran(&["npm", "cmake", "cargo"]));
        assert_eq!(
            got.skipped,
            [
                ("cargo", "build/x/Cargo.toml".to_string()),
                ("npm", "build/app/package.json".to_string()),
                ("npm", "dist/app/package.json".to_string()),
                ("npm", "out/app/package.json".to_string()),
                ("npm", "srv/target/app/package.json".to_string()),
            ]
        );
        let without_cargo = classify(r, files, &ran(&["npm"]));
        assert!(without_cargo.skipped.iter().all(|(c, _)| *c == "npm"), "{:?}", without_cargo.skipped);
    }

    /// D3: names and the two content rules; `Pipfile` beside its lock; Nix;
    /// a listed dot-directory is entered, so its inputs are C348's.
    #[test]
    fn s2004_the_kinds_of_inputs_without_reader() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        let files = vec![
            write(r, "deno/deno.json", "{}"),
            write(r, "deno/deno.lock", "{}"),
            write(r, "pkg/setup.py", "from setuptools import setup\nsetup()\n"),
            write(r, "lib/modules/setup.py", "def main():\n    pass\n"),
            write(r, "shim/setup.py", "import setuptools_scm\n"),
            write(r, "env/environment.yml", "name: e\ndependencies:\n  - numpy\n"),
            write(r, "other/environment.yml", "name: e\nvariables: {}\n"),
            write(r, "lonely/Pipfile", "[packages]\n"),
            write(r, "locked/Pipfile", "[packages]\n"),
            write(r, "locked/Pipfile.lock", "{}"),
            write(r, "c/configure.ac", "AC_INIT\n"),
            write(r, "svc/docker-compose.override.yml", "services: {}\n"),
            write(r, "svc/compose.yaml", "services: {}\n"),
            write(r, "nix/flake.nix", "{}"),
            write(r, ".devcontainer/compose.yaml", "services: {}\n"),
        ];
        let got = classify(r, files, &ran(&[]));
        let pairs: Vec<(&str, &str)> = got.without_reader.iter().map(|i| (i.kind.as_str(), i.file.as_str())).collect();
        assert_eq!(
            pairs,
            [
                ("autotools", "c/configure.ac"),
                ("compose", ".devcontainer/compose.yaml"),
                ("compose", "svc/compose.yaml"),
                ("compose", "svc/docker-compose.override.yml"),
                ("deno", "deno/deno.json"),
                ("deno", "deno/deno.lock"),
                ("python-conda", "env/environment.yml"),
                ("python-pipenv", "lonely/Pipfile"),
                ("python-setuptools", "pkg/setup.py"),
            ]
        );
        assert!(got.skipped.is_empty());
    }

    /// FR-001, FR-002: a file a component lists was read.
    #[test]
    fn s2004_a_read_file_is_not_reported() {
        let found = PassedOver {
            skipped: vec![("npm", "build/a/package.json".into()), ("npm", "build/b/package.json".into())],
            without_reader: vec![InputWithoutReader { kind: "deno".into(), file: "deno.json".into() }],
        };
        let read: BTreeSet<String> = ["build/a/package.json".to_string(), "deno.json".to_string()].into();
        let got = unread(&found, &read);
        assert_eq!(got.skipped, [("npm", "build/b/package.json".to_string())]);
        assert!(got.without_reader.is_empty());
    }

    /// Every name the classifier knows is collected by the registration.
    #[test]
    fn s2004_the_registration_collects_every_classified_name() {
        let reg = registration().unwrap();
        for name in ["package.json", "Chart.yaml", "x.gemspec", "x.csproj", "deno.json", "deno.lock", "Pipfile",
            "setup.py", "environment.yaml", "configure.in", "docker-compose.prod.yml", "compose.yaml", "build.zig"] {
            assert!(reg.patterns.is_match(format!("a/{name}")), "{name}");
        }
        let d = reg.descend_into.unwrap();
        for dir in ["build", "dist", "target", "out", ".devcontainer", ".github"] {
            assert!(d.matches(std::ffi::OsStr::new(dir)), "{dir}");
        }
        assert!(!d.matches(std::ffi::OsStr::new("node_modules")));
    }
}
