//! Spec 1543 (#1602), research R3 and R4: libraries a CMake file links by
//! link directory and plain name.
//!
//! A vendored prebuilt SDK is often consumed without `find_package`:
//!
//! ```cmake
//! target_link_directories(tgt PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/vendor/sdk/lib)
//! target_link_libraries(tgt PRIVATE sdk)
//! ```
//!
//! This module only reads those declarations, with the conditions they
//! are made under. `scan_fs::cmake_link_attach` matches them against
//! installed-library records. Nothing is evaluated: a directory that still
//! holds `${` after the common source-directory variables are substituted
//! is skipped.
//!
//! `include(<file>)` is followed, because a declaration in an included
//! file is a declaration of the including project: TheRock links its
//! vendored `wkmi` from `CMakeLists_wsl.txt`, which the reader's file
//! patterns never match and which is included only under `if (WIN_SDK)`.
//! The blocks open at the `include()` site are the included file's first
//! conditions.
//!
//! Spec 1683 (#1655): each link's chain (the include sites' branches, then
//! its own file's) is evaluated with spec 1641's rule, with the option
//! defaults in reach of its file and a build tree's configured values, so
//! the link half can tell a link that runs by default from one that does
//! not. A link inside a `function()`/`macro()` body never runs (FR-003).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use super::conditions::{Atom, Branch, Defaults, Eval};
use crate::scan_fs::package_db::installed_lib::cmake_version::{commands_checked, strip_comments};

/// The deepest `include()` chain followed from one walked file.
const MAX_INCLUDE_DEPTH: usize = 8;

/// One library name a CMake file links from one directory.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LinkDeclaration {
    /// The file holding the link (an included file names itself).
    pub file: PathBuf,
    /// The link directory, absolute and lexically normalised.
    pub directory: PathBuf,
    /// The plain library name, as written.
    pub name: String,
    /// The open blocks at the link, include sites first, as C232 writes
    /// them. Empty for an unconditional link.
    pub conditions: Vec<String>,
    /// Spec 1683: whether the link runs in the default configuration. Always
    /// true when `conditions` is empty (FR-008); false inside a function
    /// body (FR-003); otherwise the chain's evaluation is not *does not hold*.
    pub(crate) runs: bool,
    /// The chain's evaluation (`Holds` for an empty chain). Census only.
    pub(crate) eval: Eval,
    /// The census category of the atoms the evaluation read, or
    /// `function-body`; empty for an unconditional link.
    pub(crate) category: &'static str,
}

/// The census category of a link inside a `function()`/`macro()` body.
pub(crate) const CATEGORY_FUNCTION_BODY: &str = "function-body";

/// Commands that link or set link directories. Everything else is ignored.
const KEYWORDS: [&str; 10] = [
    "PUBLIC",
    "PRIVATE",
    "INTERFACE",
    "LINK_PUBLIC",
    "LINK_PRIVATE",
    "LINK_INTERFACE_LIBRARIES",
    "debug",
    "optimized",
    "general",
    "BEFORE",
];

/// Whether `item` is a plain library name: not a target (`a::b`), path,
/// generator expression, variable, flag or keyword.
pub(crate) fn is_plain_name(item: &str) -> bool {
    !item.is_empty()
        && !item.contains("::")
        && !item.contains(['/', '\\'])
        && !item.contains("$<")
        && !item.contains("${")
        && !item.starts_with('-')
        && !KEYWORDS.contains(&item)
        && item != "AFTER"
}

/// A link before pairing: its target (None for `link_libraries`), name,
/// conditions, and the directory-scope link directories open at it.
struct PendingLink {
    target: Option<String>,
    name: String,
    conditions: Vec<String>,
    /// Include sites' branches, then this file's, at the link.
    branches: Vec<Branch>,
    scoped: Vec<PathBuf>,
}

struct Ctx<'a> {
    scan_root: &'a Path,
    reach: &'a super::reach::ReachMap,
    build_tree: Option<&'a super::build_tree::BuildEvidence>,
    out: Vec<LinkDeclaration>,
}

/// Every link declaration in `files` and the files they include.
///
/// A walked file that another walked file includes is read only through
/// that include, so it is not read a second time without the include
/// site's conditions.
pub(crate) fn read_links(
    scan_root: &Path,
    files: &[PathBuf],
    reach: &super::reach::ReachMap,
    build_tree: Option<&super::build_tree::BuildEvidence>,
) -> Vec<LinkDeclaration> {
    let root = std::fs::canonicalize(scan_root).unwrap_or_else(|_| scan_root.to_path_buf());
    let mut ctx = Ctx { scan_root: &root, reach, build_tree, out: Vec::new() };
    let walked: Vec<PathBuf> = files.iter().map(|f| canon(f)).collect();
    let included: HashSet<PathBuf> = walked
        .iter()
        .flat_map(|f| {
            let dir = f.parent().map(Path::to_path_buf).unwrap_or_default();
            included_files(f, &dir, &root)
        })
        .collect();
    for f in &walked {
        if included.contains(f) {
            continue;
        }
        let dir = f.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut visited = HashSet::from([f.clone()]);
        read_file(&mut ctx, f, &dir, &[], &[], &[], 0, &mut visited);
    }
    ctx.out.sort();
    ctx.out.dedup();
    census(&ctx.out, &root);
    ctx.out
}

/// Spec 1683 research R7: one census event per distinct conditional link
/// (file, name, conditions, evaluation), read by the fixture repository's
/// `census/conditions.py` beside spec 1641's fetch and search events.
fn census(links: &[LinkDeclaration], root: &Path) {
    let mut seen: BTreeSet<(&Path, &str, &[String], Eval)> = BTreeSet::new();
    for l in links.iter().filter(|l| !l.conditions.is_empty()) {
        if !seen.insert((l.file.as_path(), l.name.as_str(), l.conditions.as_slice(), l.eval)) {
            continue;
        }
        tracing::debug!(
            target: "waybill::cmake_conditions",
            kind = "link",
            subject = l.name.as_str(),
            file = %l.file.strip_prefix(root).unwrap_or(&l.file).display(),
            versioned = false,
            category = l.category,
            eval = l.eval.as_str(),
            function_body = l.category == CATEGORY_FUNCTION_BODY,
            conditions = %serde_json::json!(l.conditions),
            "cmake: a conditional link (spec 1683)"
        );
    }
}

/// Whether a chain runs by default, its evaluation and its census category
/// (spec 1683 research R2, R5).
fn evaluate(conditions: &[String], branches: &[Branch], defaults: &Defaults) -> (bool, Eval, &'static str) {
    if conditions.is_empty() {
        return (true, Eval::Holds, "");
    }
    let mut atoms: BTreeSet<Atom> = BTreeSet::new();
    let eval = defaults.chain(Eval::Holds, branches, &[], &mut atoms);
    // `condition_string` reads a function body as holding, so FR-003 is
    // decided on the recorded strings, before the evaluation.
    if conditions.iter().any(|c| c.starts_with("function: ")) {
        return (false, eval, CATEGORY_FUNCTION_BODY);
    }
    (eval.in_scope(), eval, super::conditions::category(&atoms))
}

pub(super) fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn commands(file: &Path) -> Vec<(String, Vec<String>)> {
    let Ok(content) = std::fs::read_to_string(file) else { return Vec::new() };
    commands_checked(&strip_comments(&content))
        .0
        .into_iter()
        .map(|(n, a)| {
            let n = n.to_ascii_lowercase();
            // Spec 1683 research R3: grouping kept as spec 1641's sentinel
            // tokens, which `BlockStack` leaves out of the C235 strings.
            let a = if n == "if" || n == "elseif" { super::conditions::with_parens(a) } else { a.into_iter().map(|x| x.text).collect() };
            (n, a)
        })
        .collect()
}

/// The files `file` includes directly, resolved. `source_dir` is the
/// directory of the `CMakeLists.txt` being processed.
fn included_files(file: &Path, source_dir: &Path, root: &Path) -> Vec<PathBuf> {
    let list_dir = file.parent().unwrap_or(source_dir);
    commands(file)
        .into_iter()
        .filter(|(n, _)| n == "include")
        .filter_map(|(_, a)| resolve_include(a.first()?, source_dir, list_dir, root))
        .collect()
}

/// Substitute the source-directory variables CMake defines for a file.
/// `None` when anything else remains to expand.
pub(super) fn substitute(raw: &str, source_dir: &Path, list_dir: &Path, root: &Path) -> Option<PathBuf> {
    let (src, list, top) = (source_dir.to_string_lossy(), list_dir.to_string_lossy(), root.to_string_lossy());
    let v = raw
        .replace("${CMAKE_CURRENT_SOURCE_DIR}", &src)
        .replace("${CMAKE_CURRENT_LIST_DIR}", &list)
        .replace("${PROJECT_SOURCE_DIR}", &top)
        .replace("${CMAKE_SOURCE_DIR}", &top);
    if v.is_empty() || v.contains("${") {
        return None;
    }
    let p = Path::new(&v);
    // A relative path is relative to the current source directory.
    Some(lexical_normalize(&if p.is_absolute() { p.to_path_buf() } else { source_dir.join(p) }))
}

/// An `include()` argument naming an existing file inside the scan root.
/// A bare module name (`include(FetchContent)`) is not a path.
pub(super) fn resolve_include(arg: &str, source_dir: &Path, list_dir: &Path, root: &Path) -> Option<PathBuf> {
    if !arg.contains(['/', '\\', '.']) {
        return None;
    }
    let p = substitute(arg, source_dir, list_dir, root)?;
    (p.starts_with(root) && p.is_file()).then(|| canon(&p)).filter(|c| c.starts_with(root))
}

#[allow(clippy::too_many_arguments)]
fn read_file(
    ctx: &mut Ctx<'_>,
    file: &Path,
    source_dir: &Path,
    seed: &[String],
    seed_branches: &[Branch],
    inherited_dirs: &[PathBuf],
    depth: usize,
    visited: &mut HashSet<PathBuf>,
) {
    let list_dir = file.parent().unwrap_or(source_dir).to_path_buf();
    let root = ctx.scan_root.to_path_buf();
    let mut blocks = super::blocks::BlockStack::default();
    let mut dir_scope: Vec<PathBuf> = inherited_dirs.to_vec();
    let mut target_dirs: BTreeMap<String, BTreeSet<PathBuf>> = BTreeMap::new();
    let mut links: Vec<PendingLink> = Vec::new();
    let conditions = |blocks: &super::blocks::BlockStack| -> Vec<String> {
        seed.iter().cloned().chain(blocks.conditions()).collect()
    };
    let branches = |blocks: &super::blocks::BlockStack| -> Vec<Branch> {
        seed_branches.iter().cloned().chain(blocks.branches()).collect()
    };
    // Spec 1683 research R4: the defaults in reach of this file, once per
    // file, with a build tree's configured values over them.
    let base = ctx.reach.defaults_for(file);
    let overlay = ctx.build_tree.map(|ev| ev.overlay_for(file)).unwrap_or_default();
    let defaults = if overlay.is_empty() { base } else { base.with_overlay(&overlay) };
    for (name, args) in commands(file) {
        if blocks.observe(&name, &args) {
            continue;
        }
        let resolve = |a: &String| substitute(a, source_dir, &list_dir, &root);
        match name.as_str() {
            "link_directories" => {
                dir_scope.extend(args.iter().filter(|a| *a != "AFTER" && *a != "BEFORE").filter_map(resolve));
            }
            "target_link_directories" => {
                let Some((tgt, rest)) = args.split_first() else { continue };
                let dirs = rest.iter().filter(|a| !KEYWORDS.contains(&a.as_str())).filter_map(resolve);
                target_dirs.entry(tgt.clone()).or_default().extend(dirs);
            }
            "target_link_libraries" => {
                let Some((tgt, rest)) = args.split_first() else { continue };
                for item in rest.iter().filter(|a| is_plain_name(a)) {
                    links.push(PendingLink {
                        target: Some(tgt.clone()),
                        name: item.clone(),
                        conditions: conditions(&blocks),
                        branches: branches(&blocks),
                        scoped: dir_scope.clone(),
                    });
                }
            }
            "link_libraries" => {
                for item in args.iter().filter(|a| is_plain_name(a)) {
                    links.push(PendingLink {
                        target: None,
                        name: item.clone(),
                        conditions: conditions(&blocks),
                        branches: branches(&blocks),
                        scoped: dir_scope.clone(),
                    });
                }
            }
            "include" if depth < MAX_INCLUDE_DEPTH => {
                let Some(target) = args.first().and_then(|a| resolve_include(a, source_dir, &list_dir, &root)) else {
                    continue;
                };
                if visited.insert(target.clone()) {
                    let seed_here = conditions(&blocks);
                    let seed_branches_here = branches(&blocks);
                    read_file(ctx, &target, source_dir, &seed_here, &seed_branches_here, &dir_scope, depth + 1, visited);
                    visited.remove(&target);
                }
            }
            _ => {}
        }
    }
    // A target's link directories apply to all its links, wherever in the
    // file they are set: they are a target property.
    for link in links {
        let (runs, eval, category) = evaluate(&link.conditions, &link.branches, &defaults);
        let mut dirs: BTreeSet<PathBuf> = link.scoped.into_iter().collect();
        if let Some(t) = link.target.as_ref().and_then(|t| target_dirs.get(t)) {
            dirs.extend(t.iter().cloned());
        }
        for directory in dirs {
            ctx.out.push(LinkDeclaration {
                file: file.to_path_buf(),
                directory,
                name: link.name.clone(),
                conditions: link.conditions.clone(),
                runs,
                eval,
                category,
            });
        }
    }
}

fn lexical_normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn tree(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        for (rel, body) in files {
            let p = dir.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
        }
        let root = canon(dir.path());
        (dir, root)
    }

    /// The reader as `cmake.rs` runs it: the reach map over the walked files.
    fn declarations(root: &Path, walked: &[&str]) -> Vec<LinkDeclaration> {
        let files: Vec<PathBuf> = walked.iter().map(|w| root.join(w)).collect();
        let parsed: Vec<(PathBuf, super::super::reach::Commands)> = files
            .iter()
            .filter_map(|f| super::super::reach::parse_commands(f).map(|(c, _, _)| (f.clone(), c)))
            .collect();
        let reach = super::super::reach::compute(root, &parsed);
        read_links(root, &files, &reach, None)
    }

    fn links(root: &Path, walked: &[&str]) -> Vec<(String, String, Vec<String>)> {
        declarations(root, walked)
            .into_iter()
            .map(|l| (l.directory.strip_prefix(root).unwrap().to_string_lossy().into_owned(), l.name, l.conditions))
            .collect()
    }

    #[test]
    fn only_plain_names_are_links() {
        for n in ["wkmi", "m", "foo_bar"] {
            assert!(is_plain_name(n), "{n}");
        }
        for n in ["a::b", "lib/x.a", "${V}", "$<TARGET_FILE:x>", "-lfoo", "PRIVATE", "debug", "", "C:\\x.lib"] {
            assert!(!is_plain_name(n), "{n}");
        }
    }

    #[test]
    fn a_target_link_pairs_with_its_own_directories_only() {
        let (_d, root) = tree(&[(
            "CMakeLists.txt",
            "target_link_directories(t BEFORE PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/sdk/lib)\n\
             target_link_directories(other PRIVATE elsewhere)\n\
             target_link_libraries(t PRIVATE sdk m::m ${X})\n",
        )]);
        assert_eq!(links(&root, &["CMakeLists.txt"]), [("sdk/lib".into(), "sdk".into(), vec![])]);
    }

    #[test]
    fn link_directories_apply_to_later_links_of_any_target() {
        let (_d, root) = tree(&[(
            "CMakeLists.txt",
            "target_link_libraries(early PRIVATE before)\nlink_directories(AFTER sdk/lib)\ntarget_link_libraries(late PRIVATE after)\n",
        )]);
        assert_eq!(links(&root, &["CMakeLists.txt"]), [("sdk/lib".into(), "after".into(), vec![])]);
    }

    #[test]
    fn an_include_carries_its_site_conditions_and_its_own_directories() {
        let (_d, root) = tree(&[
            ("p/CMakeLists.txt", "if (WIN_SDK)\n  include(${CMAKE_CURRENT_SOURCE_DIR}/CMakeLists_wsl.txt)\nendif()\n"),
            (
                "p/CMakeLists_wsl.txt",
                "target_link_directories(t PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../sdk/lnx/lib)\ntarget_link_libraries(t PRIVATE sdk)\n",
            ),
        ]);
        assert_eq!(links(&root, &["p/CMakeLists.txt"]), [("sdk/lnx/lib".into(), "sdk".into(), vec!["WIN_SDK".into()])]);
    }

    #[test]
    fn list_dir_is_the_included_files_own_directory() {
        let (_d, root) = tree(&[
            ("CMakeLists.txt", "include(cmake/links.cmake)\n"),
            ("cmake/links.cmake", "link_directories(${CMAKE_CURRENT_LIST_DIR}/lib)\nlink_libraries(z)\n"),
        ]);
        // The included `.cmake` file is walked too; it is read once, through
        // the include, not again on its own.
        assert_eq!(links(&root, &["CMakeLists.txt", "cmake/links.cmake"]), [("cmake/lib".into(), "z".into(), vec![])]);
    }

    #[test]
    fn module_names_unresolved_variables_and_cycles_are_skipped() {
        let (_d, root) = tree(&[
            ("CMakeLists.txt", "include(FetchContent)\ninclude(${SOMEWHERE}/x.cmake)\ninclude(a.cmake)\n"),
            ("a.cmake", "include(${CMAKE_CURRENT_LIST_DIR}/b.cmake)\nlink_directories(d)\nlink_libraries(fromA)\n"),
            ("b.cmake", "include(${CMAKE_CURRENT_LIST_DIR}/a.cmake)\n"),
        ]);
        assert_eq!(links(&root, &["CMakeLists.txt"]), [("d".into(), "fromA".into(), vec![])]);
    }

    #[test]
    fn an_include_chain_stops_at_the_depth_bound() {
        let mut files: Vec<(String, String)> = vec![("CMakeLists.txt".into(), "include(i0.cmake)\n".into())];
        for i in 0..12 {
            files.push((format!("i{i}.cmake"), format!("include(i{}.cmake)\nlink_directories(d{i})\nlink_libraries(n{i})\n", i + 1)));
        }
        let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let (_d, root) = tree(&refs);
        let got = links(&root, &["CMakeLists.txt"]);
        assert_eq!(got.len(), MAX_INCLUDE_DEPTH, "{got:?}");
    }

    const LINK: &str = "target_link_directories(t PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/sdk/lib)\ntarget_link_libraries(t PRIVATE sdk)\n";

    /// One link to `sdk` under `body` (with `@` standing for the link):
    /// (runs, category, C235 strings).
    fn one(body: &str) -> (bool, &'static str, Vec<String>) {
        let (_d, root) = tree(&[("CMakeLists.txt", &body.replace('@', LINK))]);
        let got = declarations(&root, &["CMakeLists.txt"]);
        assert_eq!(got.len(), 1, "{got:?}");
        (got[0].runs, got[0].category, got[0].conditions.clone())
    }

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn s1683_an_unconditional_link_runs() {
        assert_eq!(one("@"), (true, "", vec![]));
    }

    #[test]
    fn s1683_conditions_that_hold_by_default_run() {
        // Background table, spec 1641's atoms; the C235 strings are the
        // pre-1683 ones (measurements/control.md).
        assert_eq!(one("if(UNIX)\n@endif()\n"), (true, "platform", strings(&["UNIX"])));
        assert_eq!(
            one("if(CMAKE_SYSTEM_NAME STREQUAL \"Linux\")\n@endif()\n"),
            (true, "platform", strings(&["CMAKE_SYSTEM_NAME STREQUAL Linux"]))
        );
        assert_eq!(one("if(WIN32)\nelse()\n@endif()\n"), (true, "platform", strings(&["else: WIN32"])));
        let (runs, _, conds) = one("if(NOT CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR)\n@endif()\n");
        assert!(runs);
        assert_eq!(conds, strings(&["NOT CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR"]));
        assert_eq!(one("option(X \"\" ON)\nif(X)\n@endif()\n"), (true, "option-on", strings(&["X"])));
        assert_eq!(one("if(SOME_UNSET_THING)\n@endif()\n"), (true, "unknown", strings(&["SOME_UNSET_THING"])));
    }

    #[test]
    fn s1683_a_default_off_option_does_not_run() {
        assert_eq!(one("option(X \"\" OFF)\nif(X)\n@endif()\n"), (false, "option-off", strings(&["X"])));
    }

    #[test]
    fn s1683_a_function_body_never_runs() {
        assert_eq!(
            one("function(helper)\n@endfunction()\nhelper()\n"),
            (false, CATEGORY_FUNCTION_BODY, strings(&["function: helper"]))
        );
        let (runs, category, _) = one("function(helper)\nif(UNIX)\n@endif()\nendfunction()\n");
        assert_eq!((runs, category), (false, CATEGORY_FUNCTION_BODY));
    }

    #[test]
    fn s1683_grouping_is_kept() {
        // (A OR B) AND C with C OFF does not hold; without the grouping,
        // A OR (B AND C) would.
        let (runs, _, conds) = one("option(A \"\" ON)\noption(C \"\" OFF)\nif((A OR B) AND C)\n@endif()\n");
        assert!(!runs);
        // C235 is byte-identical to the pre-1683 reader's (measured with
        // the branch-base binary): the grouping tokens stay out of it.
        assert_eq!(conds, strings(&["A OR B AND C"]));
    }

    #[test]
    fn s1683_an_include_site_condition_decides() {
        for (value, expected) in [("OFF", false), ("ON", true)] {
            let (_d, root) = tree(&[
                ("CMakeLists.txt", &format!("option(X \"\" {value})\nif(X)\n  include(${{CMAKE_CURRENT_SOURCE_DIR}}/sub.cmake)\nendif()\n")),
                ("sub.cmake", LINK),
            ]);
            let got = declarations(&root, &["CMakeLists.txt"]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].conditions, strings(&["X"]));
            assert_eq!(got[0].runs, expected, "option {value}");
        }
    }
}
