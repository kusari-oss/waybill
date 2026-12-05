//! Spec 1689 (#1483 slice 1): a reader that moved onto the `Cataloger`
//! trait is reachable only through it (FR-014), `read_all` takes one
//! parameter (SC-003), and a cataloger error always carries a kind and a
//! reason (spec 1692, FR-011, which replaced spec 1689's FR-010c).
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
fn the_migrated_list_is_the_expected_twenty_four() {
    assert_eq!(
        migrated(),
        [
            "bazel", "cargo", "cmake", "cocoapods", "composer", "conan", "dart", "elixir", "erlang", "gem",
            "git_submodule", "gradle", "haskell", "installed_lib", "kotlin_dsl", "nix", "npm", "nuget",
            "pants_jvm", "pants_shell", "pip", "scala", "swift", "vcpkg",
        ]
    );
}

/// Spec 1693 (SC-004): the four readers' eight fields left the pilot's
/// hand-carried output (18 fields before).
#[test]
fn the_pilot_output_has_ten_fields() {
    let text = std::fs::read_to_string(src().join("scan_fs/package_db/mod.rs")).unwrap();
    let body = text.split("struct SharedPilotOutput {").nth(1).unwrap().split("\n}\n").next().unwrap();
    let fields: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with("//") && l.contains(": ") && l.ends_with(','))
        .filter_map(|l| l.split(':').next())
        .collect();
    assert_eq!(fields.len(), 10, "{fields:?}");
    for gone in ["pip", "cmake", "cmake_fetches", "git_submodule", "git_submodule_dirs", "installed_lib"] {
        assert!(!fields.contains(&gone), "{gone} is still carried by hand");
    }
}

/// Spec 1693: the CMake reader takes `--include-vendored` from the
/// `CatalogContext`; the variable is named only where the context is built
/// and where the scan command sets it.
#[test]
fn the_vendored_flag_is_read_in_one_place() {
    let name = "\"WAYBILL_INCLUDE_VENDORED\"";
    let mut readers: Vec<String> = sources()
        .into_iter()
        .filter(|(_, text)| text.contains(name))
        .map(|(p, _)| p.strip_prefix(src()).unwrap().display().to_string())
        .collect();
    readers.sort();
    assert_eq!(readers, ["cli/scan_cmd.rs", "scan_fs/catalog/context.rs"], "{readers:?}");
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

/// Spec 1692 (FR-011), replacing spec 1689's FR-010c: a built-in cataloger
/// may return an error, and an error cannot be built without a kind and a
/// reason, because the type has no other constructor. This checks the
/// kind-less constructor is gone from the source.
#[test]
fn no_cataloger_error_is_built_without_a_kind_and_a_reason() {
    let all = sources();
    let offenders: Vec<String> = all
        .iter()
        .filter(|(_, text)| text.contains("CatalogError::new(") || text.contains("CatalogError {"))
        // The type's own definition and constructors.
        .filter(|(p, _)| *p != src().join("scan_fs/catalog/mod.rs"))
        // A different type of the same name, private to the kotlin reader.
        .filter(|(p, _)| !p.ends_with("kotlin_dsl/version_catalog.rs"))
        .map(|(p, _)| p.display().to_string())
        .collect();
    assert!(offenders.is_empty(), "a cataloger error built without its constructors: {offenders:?}");
    // Control: the search finds the constructors where the two readers
    // that return an error call them.
    let text = |rel: &str| std::fs::read_to_string(src().join(rel)).unwrap();
    assert!(text("scan_fs/package_db/npm/mod.rs").contains("CatalogError::recoverable("));
    assert!(text("scan_fs/package_db/cargo.rs").contains("CatalogError::fatal("));
    // And the definition has exactly the two constructors.
    let def = text("scan_fs/catalog/mod.rs");
    assert!(!def.contains("pub(crate) fn new("), "a kind-less constructor is back");
}

/// Spec 1692 (FR-005): every reason a failure can carry is listed in the
/// catalog row that carries it.
#[test]
fn every_failure_reason_is_in_the_catalog_row() {
    let def = std::fs::read_to_string(src().join("scan_fs/catalog/mod.rs")).unwrap();
    let body = def.split("pub(crate) fn wire(self) -> &'static str {").nth(1).unwrap().split("\n    }\n").next().unwrap();
    let reasons: Vec<&str> = body
        .lines()
        .filter_map(|l| l.split("=> \"").nth(1))
        .filter_map(|rest| rest.split('"').next())
        .collect();
    assert!(reasons.len() >= 3, "the reason strings were not found: {reasons:?}");
    let doc = std::fs::read_to_string(src().join("../../docs/reference/sbom-format-mapping.md")).unwrap();
    let row = doc.lines().find(|l| l.starts_with("| C255 |")).expect("no C255 row");
    for reason in reasons {
        assert!(row.contains(&format!("`{reason}`")), "{reason} is not in the C255 row");
    }
}
