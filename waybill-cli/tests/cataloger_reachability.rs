//! Spec 1689 (#1483 slice 1): a reader that moved onto the `Cataloger`
//! trait is reachable only through it (FR-014), `read_all` takes one
//! parameter (SC-003), and no built-in cataloger returns an error
//! (FR-010c).
//!
//! The readers' functions are private to their modules, so the compiler
//! already refuses a direct call. This test is the control on that: it
//! fails if the visibility is widened and a call added.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The reader modules named in `BUILTIN_CATALOGERS`, read from the source.
fn migrated() -> Vec<String> {
    let text = std::fs::read_to_string(src().join("scan_fs/catalog/builtin.rs")).unwrap();
    let list = text.split("BUILTIN_CATALOGERS: &[&dyn Cataloger] = &[").nth(1).unwrap();
    let list = list.split("];").next().unwrap();
    let mut out: Vec<String> = list
        .lines()
        .filter_map(|l| l.trim().strip_prefix('&'))
        .filter_map(|l| l.split("::").next())
        .map(str::to_string)
        .collect();
    out.sort();
    out
}

/// True when `file` is the reader module `module` itself: `<module>.rs` or
/// anything under `<module>/`, in `scan_fs/package_db`.
fn in_module(file: &Path, module: &str) -> bool {
    let pdb = src().join("scan_fs/package_db");
    file == pdb.join(format!("{module}.rs")) || file.starts_with(pdb.join(module))
}

/// Calls to a migrated reader's own functions from outside its module.
fn direct_calls(files: &[(PathBuf, String)], modules: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for module in modules {
        for f in ["finalize", "registration", "extract_paths", "extract_marker"] {
            let needle = format!("{module}::{f}(");
            for (path, text) in files {
                if in_module(path, module) {
                    continue;
                }
                for (n, line) in text.lines().enumerate() {
                    // `pants_shell::finalize(` must not count for `shell`,
                    // nor `nix::finalize(` for a longer module name.
                    let hit = line.match_indices(&needle).any(|(i, _)| {
                        !line[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_')
                    });
                    if hit {
                        found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                    }
                }
            }
        }
    }
    found
}

fn sources() -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    files.into_iter().map(|p| (p.clone(), std::fs::read_to_string(&p).unwrap())).collect()
}

#[test]
fn the_migrated_list_is_the_expected_eighteen() {
    assert_eq!(
        migrated(),
        [
            "bazel", "cocoapods", "composer", "conan", "dart", "elixir", "erlang", "gem",
            "gradle", "haskell", "kotlin_dsl", "nix", "nuget", "pants_jvm", "pants_shell",
            "scala", "swift", "vcpkg",
        ]
    );
}

/// Spec 1690 (FR-014, SC-007): the gradle reader takes its options from
/// the `CatalogContext`. No file of the reader names, in a string, a
/// variable the scan command sets from a flag.
#[test]
fn the_gradle_reader_names_no_flag_set_variable() {
    let names = ["\"WAYBILL_GRADLE_", "\"WAYBILL_OFFLINE\""];
    let gradle = src().join("scan_fs/package_db/gradle");
    let offenders: Vec<String> = sources()
        .into_iter()
        .filter(|(p, _)| p.starts_with(&gradle))
        .flat_map(|(p, text)| {
            text.lines()
                .enumerate()
                .filter(|(_, l)| names.iter().any(|n| l.contains(n)))
                .map(|(n, l)| format!("{}:{}: {}", p.display(), n + 1, l.trim()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(offenders.is_empty(), "the gradle reader reads the environment:\n{}", offenders.join("\n"));
    // Control: the search finds them where they are read.
    let context = std::fs::read_to_string(src().join("scan_fs/catalog/context.rs")).unwrap();
    assert!(names.iter().all(|n| context.contains(n)), "the control found nothing in catalog/context.rs");
}

#[test]
fn no_migrated_reader_is_called_outside_its_module() {
    let calls = direct_calls(&sources(), &migrated());
    assert!(calls.is_empty(), "migrated readers called around the Cataloger trait:\n{}", calls.join("\n"));
}

/// Control: the search finds a direct call when there is one.
#[test]
fn the_search_finds_a_direct_call() {
    let fake = vec![(
        src().join("scan_fs/package_db/mod.rs"),
        "    let x = erlang::finalize(paths, false, &set);\n    let y = not_erlang::finalize(1);\n".to_string(),
    )];
    let calls = direct_calls(&fake, &["erlang".to_string()]);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].contains("erlang::finalize(paths"));
    // The reader's own module may call its own functions.
    let own = vec![(src().join("scan_fs/package_db/erlang.rs"), "erlang::finalize(x)".to_string())];
    assert!(direct_calls(&own, &["erlang".to_string()]).is_empty());
}

/// SC-003.
#[test]
fn read_all_takes_one_parameter() {
    let text = std::fs::read_to_string(src().join("scan_fs/package_db/mod.rs")).unwrap();
    let sig = text.split("pub fn read_all(").nth(1).unwrap();
    let params = sig.split(") -> ").next().unwrap();
    let names: Vec<&str> = params.split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].starts_with("ctx:"), "{names:?}");
}

/// FR-010c: until a cataloger error is recorded in the emitted document,
/// only test catalogers construct one.
#[test]
fn no_reader_module_constructs_a_catalog_error() {
    let pdb = src().join("scan_fs/package_db");
    let offenders: Vec<String> = sources()
        .into_iter()
        .filter(|(p, _)| p.starts_with(&pdb) && *p != pdb.join("mod.rs"))
        .filter(|(_, text)| text.contains("CatalogError::new("))
        .map(|(p, _)| p.display().to_string())
        .collect();
    assert!(offenders.is_empty(), "built-in catalogers must not return an error yet (FR-010c): {offenders:?}");
    // `mod.rs` holds only tests that use the synthetic cataloger; it does
    // not construct the error either.
    let mod_rs = std::fs::read_to_string(pdb.join("mod.rs")).unwrap();
    assert!(!mod_rs.contains("CatalogError::new("));
}
