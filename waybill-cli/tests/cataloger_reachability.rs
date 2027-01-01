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

/// The scanner's crate, which holds `scan_fs` (spec 2025).
fn scan() -> PathBuf {
    crate::common::workspace_root().join("waybill-scan/src")
}

/// Where the cataloger interface (`CatalogError`, `Reason`) is defined.
fn catalog_def() -> PathBuf {
    crate::common::workspace_root().join("waybill-catalog/src/catalog/mod.rs")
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
    let text = std::fs::read_to_string(scan().join("scan_fs/catalog/builtin.rs")).unwrap();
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
/// anything under `<module>/`, in `scan_fs/package_db` or at the root of a
/// family crate's `src/` (spec 2025).
fn in_module(file: &Path, module: &str) -> bool {
    static DIRS: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();
    let dirs = DIRS.get_or_init(|| {
        std::iter::once(scan().join("scan_fs/package_db"))
            .chain(crate::common::program_src_dirs().into_iter().filter(|d| *d != src()))
            .collect()
    });
    dirs.iter().any(|dir| file == dir.join(format!("{module}.rs")) || file.starts_with(dir.join(module)))
}

/// Calls to a migrated reader's own functions from outside its module.
fn direct_calls(files: &[(PathBuf, String)], modules: &[String]) -> Vec<String> {
    // Spec 2022: one pass over each line, instead of one per module and
    // function (modules x functions x lines took 17 s). For each
    // `::<function>(`, the identifier just before it is the module: so
    // `pants_shell::finalize(` names `pants_shell`, never `shell`.
    let modules: std::collections::BTreeSet<&str> = modules.iter().map(String::as_str).collect();
    let mut found = Vec::new();
    for (path, text) in files {
        for (n, line) in text.lines().enumerate() {
            if !line.contains("::") {
                continue;
            }
            for f in ["finalize", "registration", "extract_paths", "extract_marker"] {
                let needle = format!("::{f}(");
                for (i, _) in line.match_indices(&needle) {
                    let before = &line[..i];
                    let start = before
                        .char_indices()
                        .rev()
                        .take_while(|(_, c)| c.is_alphanumeric() || *c == '_')
                        .last()
                        .map_or(i, |(j, _)| j);
                    let module = &before[start..];
                    if modules.contains(module) && !in_module(path, module) {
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
    for dir in crate::common::program_src_dirs() {
        rust_files(&dir, &mut files);
    }
    files.into_iter().map(|p| (p.clone(), std::fs::read_to_string(&p).unwrap())).collect()
}

#[test]
fn the_migrated_list_is_the_expected_forty() {
    // 39 module names: `yocto` holds two catalogers (the recipe reader and,
    // since spec 1697, the image-manifest reader).
    // Spec 1970: `package_archive` holds two too (`gem_file`, `crate_file`).
    // Spec 2015 adds `deno`.
    assert_eq!(
        migrated(),
        [
            "alpm", "apk", "bazel", "brew", "cargo", "cmake", "cocoapods", "composer", "conan", "dart", "deno", "dpkg",
            "elixir", "erlang", "gem", "git_submodule", "go_binary", "golang", "gradle", "haskell", "helm",
            "installed_lib", "ipk_file", "kotlin_dsl", "maven", "nix", "npm", "nuget", "opkg", "package_archive",
            "package_archive", "pants", "pants_go",
            "pants_jvm", "pants_shell", "pip", "rpm", "rpm_file", "scala", "swift", "therock", "vcpkg", "yocto", "yocto",
        ]
    );
}

/// Spec 1694: the call paths of the five readers that moved in that slice.
/// They are not all `<module>::<function>(`, which is what `direct_calls`
/// looks for: yocto's reader is `yocto::recipe::read`, golang's functions
/// are under `golang::legacy` or re-exported, and some are passed as a
/// function value with no call parenthesis.
const SPEC_1694_CALL_PATHS: &[(&str, &str)] = &[
    ("yocto", "yocto::registration"),
    ("yocto", "yocto::extract_paths"),
    ("yocto", "yocto::recipe::read("),
    ("pants_go", "pants_go::registration"),
    ("pants_go", "pants_go::extract_paths"),
    ("pants_go", "pants_go::read("),
    ("golang", "golang::read("),
    ("golang", "golang::legacy::read("),
    ("golang", "golang::legacy::registration"),
    ("golang", "golang::legacy::extract_paths"),
    ("rpm_file", "rpm_file::registration"),
    ("ipk_file", "ipk_file::registration"),
];

/// Spec 1696: the call paths of the eight readers that moved in that
/// slice, of the claim collection that moved into the `.ipk` cataloger,
/// and of the record owners that became a fact of the pip cataloger.
const SPEC_1696_CALL_PATHS: &[(&str, &str)] = &[
    ("dpkg", "dpkg::read("),
    ("dpkg", "dpkg::collect_claimed_paths("),
    ("apk", "apk::read("),
    ("apk", "apk::collect_claimed_paths("),
    ("alpm", "alpm::read("),
    ("alpm", "alpm::collect_claimed_paths("),
    ("brew", "brew::read("),
    ("opkg", "opkg::read("),
    ("opkg", "opkg::try_read("),
    ("opkg", "opkg::collect_claimed_paths("),
    ("rpm", "rpm::read("),
    ("rpm", "rpm::try_read("),
    ("rpm", "rpm::collect_claimed_paths("),
    ("ipk_file", "ipk_file::collect_claimed_paths("),
    ("pip", "pip::collect_record_owners("),
    ("go_binary", "go_binary::finalize("),
    ("go_binary", "go_binary::registration"),
    ("go_binary", "go_binary::extract_paths"),
    ("maven", "maven::finalize("),
    ("maven", "maven::read_with_claims("),
    ("maven", "maven::registration"),
    ("maven", "maven::extract_paths"),
];

/// Lines outside a reader's own module, and outside comments, that name
/// one of its call paths.
fn calls_by_path(files: &[(PathBuf, String)]) -> Vec<String> {
    calls_by(files, SPEC_1694_CALL_PATHS)
}

fn calls_by(files: &[(PathBuf, String)], paths: &[(&str, &str)]) -> Vec<String> {
    let mut found = Vec::new();
    for (module, needle) in paths {
        for (path, text) in files {
            if in_module(path, module) {
                continue;
            }
            for (n, line) in text.lines().enumerate() {
                if !line.trim_start().starts_with("//") && line.contains(needle) {
                    found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                }
            }
        }
    }
    found
}

/// Spec 1694 (FR-005, SC-004). Still called by name, and matched by no
/// path above: `pants_go::enrich` (a later pass over the scan's result)
/// and `yocto::manifest::read` (a reader that does not use the shared
/// walk).
#[test]
fn none_of_the_five_is_called_around_the_interface() {
    let calls = calls_by_path(&sources());
    assert!(calls.is_empty(), "called around the Cataloger trait:\n{}", calls.join("\n"));
}

/// Control: the search finds every direct call there was at the base
/// commit (`9eddd9d5`, `package_db/mod.rs`; the 11 lines below are copied
/// from it). A path it missed would make the test above pass unexamined.
#[test]
fn the_path_search_finds_every_call_there_was() {
    let base = [
        "    out.extend(yocto::recipe::read(",
        "    out.extend(pants_go::read(rootfs, exclude_set));",
        "    let (golang_entries, go_signals) = golang::read(",
        "    if let Some(r) = register(\"ipk_file\", ipk_file::registration(rootfs, ipk_config)) {",
        "        rpm_file::registration(rootfs, distro_version, rpm_config),",
        "    if let Some(r) = register(\"pants_go\", pants_go::registration()) {",
        "    if let Some(r) = register(\"golang\", golang::legacy::registration()) {",
        "    if let Some(r) = register(\"yocto_layers\", yocto::registration()) {",
        "        .map(|reg| pants_go::extract_paths(reg).build_files)",
        "        .map(|reg| golang::legacy::extract_paths(reg).go_mod_paths)",
        "        .map(yocto::extract_paths)",
    ];
    for line in base {
        let fake = vec![(scan().join("scan_fs/package_db/mod.rs"), line.to_string())];
        assert_eq!(calls_by_path(&fake).len(), 1, "not found, or found twice: {line}");
    }
    // A comment naming a path, and the two passes that stay, are not calls.
    for line in [
        "    // `golang::read(` used to be called here",
        "    crate::scan_fs::package_db::pants_go::enrich(",
        "    out.extend(yocto::manifest::read(rootfs));",
    ] {
        let fake = vec![(scan().join("scan_fs/package_db/mod.rs"), line.to_string())];
        assert!(calls_by_path(&fake).is_empty(), "{line}");
    }
    // A reader's own module may name its own functions.
    let own = vec![(crate::common::workspace_root().join("waybill-go/src/golang/legacy.rs"), "golang::legacy::registration()".to_string())];
    assert!(calls_by_path(&own).is_empty());
}

/// Spec 1696 (FR-006, FR-015, SC-003).
#[test]
fn none_of_the_eight_is_called_around_the_interface() {
    let calls = calls_by(&sources(), SPEC_1696_CALL_PATHS);
    assert!(calls.is_empty(), "called around the Cataloger trait:\n{}", calls.join("\n"));
}

/// Control: the search finds every direct call there was at the base
/// commit (`d3793c98`, `package_db/mod.rs`; the 20 lines below are copied
/// from it).
#[test]
fn the_1696_path_search_finds_every_call_there_was() {
    let base = [
        "    match dpkg::read(rootfs, &deb_namespace, distro_version.as_deref()) {",
        "            dpkg::collect_claimed_paths(",
        "    match apk::read(rootfs, &apk_namespace, distro_version.as_deref()) {",
        "            apk::collect_claimed_paths(",
        "    match alpm::read(rootfs, &alpm_namespace, distro_version.as_deref()) {",
        "            alpm::collect_claimed_paths(",
        "    match brew::read(rootfs) {",
        "    let (opkg_entries, opkg_ctx) = opkg::read(rootfs);",
        "    let _ = opkg::collect_claimed_paths(",
        "    ipk_file::collect_claimed_paths(",
        "    let record_owners = pip::collect_record_owners(rootfs);",
        "    out.extend(rpm::read(rootfs, include_dev, distro_version.as_deref()));",
        "    rpm::collect_claimed_paths(",
        "    let (go_binary_entries, go_binary_main_modules) = go_binary::finalize(",
        "        Some(paths) => maven::finalize(",
        "        None => maven::read_with_claims(",
        "    if let Some(r) = register(\"maven\", maven::registration()) {",
        "        if let Some(r) = register(\"go_binary\", go_binary::registration()) {",
        "        .map(maven::extract_paths);",
        "        .map(|reg| go_binary::extract_paths(reg).candidate_paths)",
    ];
    for line in base {
        let fake = vec![(scan().join("scan_fs/package_db/mod.rs"), line.to_string())];
        assert_eq!(calls_by(&fake, SPEC_1696_CALL_PATHS).len(), 1, "not found, or found twice: {line}");
    }
    // Not calls: a comment, the readers that stay, and the deep-hash
    // passes that read a database's file lists.
    for line in [
        "    // `dpkg::read(` used to be called here",
        "    out.extend(yocto::manifest::read(rootfs));",
        "    out.extend(rpmdb_bdb::read(rootfs, include_legacy_rpmdb));",
        "    match helm::read(rootfs, helm_render_mode, &mut diagnostics) {",
        "    let lists = rpm::read_file_lists(rootfs);",
        "    let lists = apk::read_file_lists(rootfs);",
        "    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::RPM));",
    ] {
        let fake = vec![(scan().join("scan_fs/package_db/mod.rs"), line.to_string())];
        assert!(calls_by(&fake, SPEC_1696_CALL_PATHS).is_empty(), "{line}");
    }
    // A reader's own module may name its own functions.
    let own = vec![(scan().join("scan_fs/package_db/dpkg.rs"), "        let entries = match read(ctx.root, dpkg::read(".to_string())];
    assert!(calls_by(&own, SPEC_1696_CALL_PATHS).is_empty());
}

/// Spec 1697: the last readers `read_all` called by name, and the stub
/// that was deleted.
const SPEC_1697_CALL_PATHS: &[(&str, &str)] = &[
    ("yocto", "yocto::manifest::read("),
    ("pants", "pants::read_with_summary("),
    ("pants", "pants::read("),
    ("helm", "helm::read("),
    ("rpmdb_bdb", "rpmdb_bdb::"),
];

/// Spec 1697 (FR-007, FR-016, SC-004): `read_all` calls no reader by name.
#[test]
fn none_of_the_last_four_is_called_around_the_interface() {
    let calls = calls_by(&sources(), SPEC_1697_CALL_PATHS);
    assert!(calls.is_empty(), "called around the Cataloger trait:\n{}", calls.join("\n"));
    // The stub's module is gone, not only its call.
    assert!(!scan().join("scan_fs/package_db/rpmdb_bdb.rs").exists());
    let named: Vec<String> = sources()
        .into_iter()
        .filter(|(_, text)| text.lines().any(|l| !l.trim_start().starts_with("//") && l.contains("rpmdb_bdb")))
        .map(|(p, _)| p.display().to_string())
        .collect();
    assert!(named.is_empty(), "the deleted stub is still named: {named:?}");
}

/// Control: the search finds each of the four direct calls there were at
/// the base commit (`18f4e022`, `package_db/mod.rs`; copied from it).
#[test]
fn the_1697_path_search_finds_every_call_there_was() {
    let base = [
        "    out.extend(yocto::manifest::read(rootfs));",
        "    let (pants_components, python_resolve_part) = pants::read_with_summary(rootfs);",
        "    match helm::read(rootfs, helm_render_mode, &mut diagnostics) {",
        "    out.extend(rpmdb_bdb::read(rootfs, include_legacy_rpmdb));",
    ];
    for line in base {
        let fake = vec![(scan().join("scan_fs/package_db/mod.rs"), line.to_string())];
        assert_eq!(calls_by(&fake, SPEC_1697_CALL_PATHS).len(), 1, "not found, or found twice: {line}");
    }
    for line in [
        "    // `helm::read(` used to be called here",
        "    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::HELM));",
        "    diagnostics.helm_extraction_mode = shared_pilot.catalog.resolve(&helm::EXTRACTION_MODE);",
        "        shared_pilot.catalog.take_fact(&pants::RESOLVE_PART).into_iter().map(|(_, part)| part),",
        "    out.extend(yocto::recipe_entries(rootfs));",
    ] {
        let fake = vec![(scan().join("scan_fs/package_db/mod.rs"), line.to_string())];
        assert!(calls_by(&fake, SPEC_1697_CALL_PATHS).is_empty(), "{line}");
    }
    let own = vec![(scan().join("scan_fs/package_db/helm.rs"), "match helm::read(ctx.root, ctx.helm) {".to_string())];
    assert!(calls_by(&own, SPEC_1697_CALL_PATHS).is_empty());
}

/// Spec 1697 (FR-010): the Helm reader takes its options from the
/// `CatalogContext`. Outside the context builder and the scan command,
/// no source file reads or sets a Helm variable.
#[test]
fn the_helm_reader_names_no_variable() {
    let name = "\"WAYBILL_HELM_";
    let mut namers: Vec<String> = sources()
        .into_iter()
        .filter(|(_, text)| text.contains(name))
        .map(|(p, _)| p.strip_prefix(crate::common::workspace_root()).unwrap().display().to_string())
        .collect();
    namers.sort();
    assert_eq!(namers, ["waybill-cli/src/cli/scan_cmd.rs", "waybill-scan/src/scan_fs/catalog/context.rs"], "{namers:?}");
    // Control: the builder names both variables.
    let context = std::fs::read_to_string(scan().join("scan_fs/catalog/context.rs")).unwrap();
    for variable in ["\"WAYBILL_HELM_RENDER\"", "\"WAYBILL_HELM_RENDER_TIMEOUT_SECS\""] {
        assert!(context.contains(variable), "{variable} is not read in catalog/context.rs");
    }
}

/// Spec 1694 (FR-009): the Go reader takes the options a flag sets from
/// the `CatalogContext`. No file of the reader reads one of those
/// variables. (`WAYBILL_OFFLINE` stays read in the graph resolver:
/// `specs/1694-five-readers-on-trait/measurements/environment.md`.)
#[test]
fn the_go_reader_reads_no_flag_set_option() {
    let moved = ["WAYBILL_NO_GO_PROXY_FETCH", "WAYBILL_WARM_GO_CACHE_MODE", "WAYBILL_WARM_GO_CACHE_CONCURRENCY"];
    let reads = |text: &str| -> Vec<&str> {
        moved
            .into_iter()
            .filter(|name| text.contains(&format!("env::var(\"{name}\"")) || text.contains(&format!("env::var_os(\"{name}\"")))
            .collect()
    };
    let golang = crate::common::workspace_root().join("waybill-go/src/golang");
    let files: Vec<(PathBuf, String)> = sources().into_iter().filter(|(p, _)| p.starts_with(&golang)).collect();
    assert!(!files.is_empty(), "no Go reader source under {}", golang.display());
    let offenders: Vec<String> = files
        .into_iter()
        .filter(|(_, text)| !reads(text).is_empty())
        .map(|(p, _)| p.display().to_string())
        .collect();
    assert!(offenders.is_empty(), "the Go reader reads a flag-set variable: {offenders:?}");
    // Control: the search finds all three where the context is built.
    let context = std::fs::read_to_string(scan().join("scan_fs/catalog/context.rs")).unwrap();
    assert_eq!(reads(&context), moved, "the control found less than the three in catalog/context.rs");
}

/// Spec 1693, 1694 and 1696 (SC-003): what the pilot carries is the
/// catalog and nothing by hand (18 fields before spec 1693, 10 before
/// spec 1694, 3 before spec 1696).
#[test]
fn the_pilot_output_has_one_field() {
    let text = std::fs::read_to_string(scan().join("scan_fs/package_db/mod.rs")).unwrap();
    let body = text.split("struct SharedPilotOutput {").nth(1).unwrap().split("\n}\n").next().unwrap();
    let fields: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with("//") && l.contains(": ") && l.ends_with(','))
        .filter_map(|l| l.split(':').next())
        .collect();
    assert_eq!(fields, ["catalog"]);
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
        .map(|(p, _)| p.strip_prefix(crate::common::workspace_root()).unwrap().display().to_string())
        .collect();
    readers.sort();
    assert_eq!(readers, ["waybill-cli/src/cli/scan_cmd.rs", "waybill-scan/src/scan_fs/catalog/context.rs"], "{readers:?}");
}

/// Spec 1690 (FR-014, SC-007): the gradle reader takes its options from
/// the `CatalogContext`. No file of the reader names, in a string, a
/// variable the scan command sets from a flag.
#[test]
fn the_gradle_reader_names_no_flag_set_variable() {
    let names = ["\"WAYBILL_GRADLE_", "\"WAYBILL_OFFLINE\""];
    let gradle = crate::common::workspace_root().join("waybill-jvm/src/gradle");
    let files: Vec<(PathBuf, String)> = sources().into_iter().filter(|(p, _)| p.starts_with(&gradle)).collect();
    assert!(!files.is_empty(), "no gradle reader source under {}", gradle.display());
    let offenders: Vec<String> = files
        .into_iter()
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
    let context = std::fs::read_to_string(scan().join("scan_fs/catalog/context.rs")).unwrap();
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
        scan().join("scan_fs/package_db/mod.rs"),
        "    let x = erlang::finalize(paths, false, &set);\n    let y = not_erlang::finalize(1);\n".to_string(),
    )];
    let calls = direct_calls(&fake, &["erlang".to_string()]);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].contains("erlang::finalize(paths"));
    // The reader's own module may call its own functions.
    let own = vec![(scan().join("scan_fs/package_db/erlang.rs"), "erlang::finalize(x)".to_string())];
    assert!(direct_calls(&own, &["erlang".to_string()]).is_empty());
}

/// SC-003.
#[test]
fn read_all_takes_one_parameter() {
    let text = std::fs::read_to_string(scan().join("scan_fs/package_db/mod.rs")).unwrap();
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
        .filter(|(p, _)| *p != catalog_def())
        // A different type of the same name, private to the kotlin reader.
        .filter(|(p, _)| !p.ends_with("kotlin_dsl/version_catalog.rs"))
        .map(|(p, _)| p.display().to_string())
        .collect();
    assert!(offenders.is_empty(), "a cataloger error built without its constructors: {offenders:?}");
    // Control: the search finds the constructors where the two readers
    // that return an error call them.
    // (npm was the recoverable example until spec 1698, when a version 1
    // lockfile stopped being an error of the whole reader.)
    assert!(std::fs::read_to_string(crate::common::workspace_root().join("waybill-helm/src/helm.rs")).unwrap().contains("CatalogError::recoverable("));
    assert!(std::fs::read_to_string(crate::common::workspace_root().join("waybill-cargo/src/cargo.rs")).unwrap().contains("CatalogError::fatal("));
    // And the definition has exactly the two constructors.
    let def = std::fs::read_to_string(catalog_def()).unwrap();
    assert!(def.contains("pub fn recoverable(") && def.contains("pub fn fatal("), "the two constructors moved");
    assert!(!def.contains("fn new("), "a kind-less constructor is back");
}

/// Spec 1692 (FR-005): every reason a failure can carry is listed in the
/// catalog row that carries it.
#[test]
fn every_failure_reason_is_in_the_catalog_row() {
    let def = std::fs::read_to_string(catalog_def()).unwrap();
    let body = def.split("pub fn wire(self) -> &'static str {").nth(1).unwrap().split("\n    }\n").next().unwrap();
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

/// Spec 1699 (#1483 slice 3c-2): the binary tier's entry point, called by
/// `scan_path` until then.
const SPEC_1699_CALL_PATHS: &[(&str, &str)] = &[("binary", "binary::read(")];

/// Spec 1699 (FR-014): the scan's outer function does not call the binary
/// tier, and (FR-008) does not read the tier's setting from the
/// environment.
#[test]
fn the_binary_tier_is_not_called_around_the_interface() {
    let calls = calls_by(&sources(), SPEC_1699_CALL_PATHS);
    assert!(calls.is_empty(), "called around the Cataloger trait:\n{}", calls.join("\n"));
    let outer = std::fs::read_to_string(scan().join("scan_fs/mod.rs")).unwrap();
    assert!(!outer.contains("\"WAYBILL_INCLUDE_TEST_BINARIES\""), "scan_path reads the binary tier's setting itself");
    // It is read in the one place the context is built.
    let context = std::fs::read_to_string(scan().join("scan_fs/catalog/context.rs")).unwrap();
    assert!(context.contains("\"WAYBILL_INCLUDE_TEST_BINARIES\""));
}

/// Control: the search finds the call there was at the base commit
/// (`1593b881`, `scan_fs/mod.rs`; copied from it), and the variable read.
#[test]
fn the_1699_path_search_finds_the_call_there_was() {
    let line = "        let (binary_entries, owned_binaries, archive_findings) = binary::read(";
    let fake = vec![(scan().join("scan_fs/mod.rs"), line.to_string())];
    assert_eq!(calls_by(&fake, SPEC_1699_CALL_PATHS).len(), 1, "not found, or found twice");
    for line in [
        "        // `binary::read(` used to be called here",
        "        let binary_tier = scan_result.binary_tier;",
        "            None => binary::installed_tree(",
    ] {
        let fake = vec![(scan().join("scan_fs/mod.rs"), line.to_string())];
        assert!(calls_by(&fake, SPEC_1699_CALL_PATHS).is_empty(), "{line}");
    }
    let base = "        let include_test_binaries = std::env::var(\"WAYBILL_INCLUDE_TEST_BINARIES\")";
    assert!(base.contains("\"WAYBILL_INCLUDE_TEST_BINARIES\""));
}

/// Spec 1700 (#1483 slice 3c-3): what the scan command called by hand
/// until then.
const SPEC_1700_SCAN_CMD_CALLS: &[&str] = &["scan_fs::scan_path(", "walk_file_tier(", "archive::descend("];

/// Lines of `text` that are not comments and contain `needle`.
fn code_lines<'t>(text: &'t str, needle: &str) -> Vec<&'t str> {
    text.lines().filter(|l| !l.trim_start().starts_with("//") && l.contains(needle)).collect()
}

/// `text` up to its first `#[cfg(test)]`: the production part of a file
/// whose tests are at its end.
fn production(text: &str) -> &str {
    text.split("#[cfg(test)]").next().unwrap()
}

fn scan_cmd_calls(text: &str) -> Vec<String> {
    SPEC_1700_SCAN_CMD_CALLS.iter().flat_map(|n| code_lines(text, n)).map(str::to_string).collect()
}

/// Spec 1700 (FR-007, FR-014): the scan command calls neither the file
/// tier's walker nor the descent, nor `scan_path`; the descent's one caller
/// is the scan's entry point; and (FR-010) neither module reads an
/// environment variable.
#[test]
fn the_file_tier_and_the_descent_are_not_called_around_the_interface() {
    let scan_cmd = std::fs::read_to_string(src().join("cli/scan_cmd.rs")).unwrap();
    let calls = scan_cmd_calls(&scan_cmd);
    assert!(calls.is_empty(), "the scan command calls around the interface:\n{}", calls.join("\n"));
    let mut descend = Vec::new();
    for (path, text) in sources() {
        if path.starts_with(scan().join("scan_fs/archive")) {
            continue;
        }
        for line in code_lines(production(&text), "archive::descend(") {
            descend.push(format!("{}: {}", path.display(), line.trim()));
        }
    }
    assert_eq!(descend.len(), 1, "{descend:?}");
    assert!(descend[0].contains("scan_fs/mod.rs"), "{descend:?}");
    // Spec 2025: the file tier, the archives' extraction and the descent are
    // in waybill-scan.
    for dir in [scan().join("file_tier"), scan().join("archive"), scan().join("scan_fs/archive")] {
        let mut files = Vec::new();
        rust_files(&dir, &mut files);
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            let reads = code_lines(production(&text), "env::var");
            assert!(reads.is_empty(), "{} reads the environment: {reads:?}", f.display());
        }
    }
}

/// Control: the search finds each call the scan command made at the base
/// commit (`890c212`, `cli/scan_cmd.rs`; copied from it), and the
/// environment search finds an added read.
#[test]
fn the_1700_search_finds_the_calls_there_were() {
    let base = [
        "    let mut scan_result = scan_fs::scan_path(",
        "            let mut result = scan_fs::scan_path(",
        "                let (entries, _stats) = scan_fs::file_tier::walker::walk_file_tier(dir, &cfg);",
        "        scan_fs::archive::descend(&mut scan_result, &root_path, &budget, &rescan);",
        "            scan_fs::file_tier::walker::walk_file_tier(&root_path, &walker_cfg);",
    ];
    assert_eq!(scan_cmd_calls(&base.join("\n")).len(), 5);
    for line in [
        "    // `scan_fs::scan_path(` used to be called here",
        "    let scan_result = scan_fs::scan(&scan_fs::ScanRequest {",
        "            scan_fs::catalog::dispatch::run_resolved(scan_fs::catalog::builtin::RESOLVED_CATALOGERS, &ctx)?",
    ] {
        assert!(scan_cmd_calls(line).is_empty(), "{line}");
    }
    let added = "fn f() { let _ = std::env::var(\"WAYBILL_FIXTURE\"); }\n#[cfg(test)]\nmod tests {}";
    assert_eq!(code_lines(production(added), "env::var").len(), 1);
    assert!(code_lines(production("#[cfg(test)]\nfn t() { std::env::var(\"X\"); }"), "env::var").is_empty());
}

/// Spec 1700 (research R5): the scan command marks main modules before
/// the resolved phase runs, so a resolved-phase failure cannot withdraw
/// the root; and decides the exit status after it, so such a failure
/// counts for `--fail-on-lost-reader`.
///
/// Spec 1719 moved the resolved phase into the command's pass list
/// (`pass:resolved-phase`); the check follows it there.
#[test]
fn the_resolved_phase_runs_after_the_marking_and_before_the_status() {
    let text = std::fs::read_to_string(src().join("cli/scan_cmd.rs")).unwrap();
    let at = |needle: &str| {
        let hits: Vec<usize> = text.match_indices(needle).map(|(i, _)| i).collect();
        assert_eq!(hits.len(), 1, "{needle}: {hits:?}");
        hits[0]
    };
    // Spec 1719: the resolved phase is `pass:resolved-phase`, run by the
    // command's list; the failure list goes into its state and comes back.
    // Spec 1720: the marking is `pass:mark-uncontained`, first in the
    // pre-join list, whose state takes the failure list first and gives it
    // back before part 3a's state takes it.
    let all = |needle: &str| -> Vec<usize> { text.match_indices(needle).map(|(i, _)| i).collect() };
    let pre_join = at("scan_fs::catalog::passes::run_passes_async(&order, &mut state, &mut recorded)");
    let into_state = all("        failures: cataloger_failures,\n");
    let resolved = at("scan_fs::catalog::passes::run_passes(&order, &mut state, &mut recorded)?;");
    let back = all("        failures: mut cataloger_failures,\n");
    let status = at("let exit_status = lost_reader_status(");
    assert_eq!((into_state.len(), back.len()), (2, 2), "two states take and return the failure list");
    assert!(
        into_state[0] < pre_join && pre_join < back[0] && back[0] < into_state[1] && into_state[1] < resolved,
        "the resolved phase runs before the main modules are marked"
    );
    assert!(resolved < back[1] && back[1] < status, "the exit status is decided before the resolved phase");
    let pre = std::fs::read_to_string(src().join("cli/pre_join_passes.rs")).unwrap();
    let mark = pre.split("static MARK_UNCONTAINED").nth(1).unwrap().split("\n};\n").next().unwrap();
    assert!(mark.contains("crate::generate::root_selector::mark_uncontained("), "pass:mark-uncontained does not mark");
    let list = pre.split("pub(crate) static PRE_JOIN_PASSES").nth(1).unwrap();
    assert!(
        list.trim_start().starts_with(": &[Step<PreJoinState>] = &[\n    Step::Pass(&MARK_UNCONTAINED),"),
        "pass:mark-uncontained is not first in the pre-join list"
    );
    // The phase's failures join the list at both points. No built-in
    // resolved-phase cataloger can fail in a released binary, so this is
    // checked on the source (mutations M19, M20).
    let passes = std::fs::read_to_string(src().join("cli/command_passes.rs")).unwrap();
    let phase = passes.split("fn resolved_phase(").nth(1).unwrap().split("\n}\n").next().unwrap();
    assert!(phase.contains("s.failures.extend(outputs.take_failures());"), "the scan site's resolved-phase failures are not recorded before the status");
    assert!(passes.contains("    run: |s| resolved_phase(s, scan_fs::catalog::builtin::RESOLVED_CATALOGERS),"), "pass:resolved-phase does not run the built-in resolved phase");
    let outer = std::fs::read_to_string(scan().join("scan_fs/mod.rs")).unwrap();
    let member = outer.split("fn scan_member(").nth(1).unwrap().split("\n}\n").next().unwrap();
    assert!(member.contains("result.cataloger_failures.extend(outputs.take_failures());"), "a member's resolved-phase failures are dropped");
}

/// Spec 1700 (US2, SC-004): the file tier's settings are built in one
/// place. Control: two of each in the scan command at the base commit.
#[test]
fn the_file_tier_is_set_up_in_one_place() {
    let needles = ["WalkerConfig {", "build_orphan_exclusion_globs(", "DedupeIndex::build("];
    for needle in needles {
        let mut hits = Vec::new();
        for (path, text) in sources() {
            for line in code_lines(production(&text), needle) {
                if line.contains("fn build_orphan_exclusion_globs(") || line.contains("pub(crate) struct WalkerConfig") {
                    continue;
                }
                hits.push(format!("{}: {}", path.display(), line.trim()));
            }
        }
        assert_eq!(hits.len(), 1, "{needle}: {hits:#?}");
        assert!(hits[0].contains("file_tier/mod.rs"), "{needle}: {hits:?}");
    }
    let base = [
        "                let globs = scan_fs::file_tier::content_shape::build_orphan_exclusion_globs();",
        "                    _ => scan_fs::file_tier::dedupe::DedupeIndex::build(&result.components)",
        "                let cfg = scan_fs::file_tier::walker::WalkerConfig {",
        "        let exclusion_globs = scan_fs::file_tier::content_shape::build_orphan_exclusion_globs();",
        "            _ => scan_fs::file_tier::dedupe::DedupeIndex::build(&components)",
        "        let walker_cfg = scan_fs::file_tier::walker::WalkerConfig {",
    ]
    .join("\n");
    for needle in needles {
        assert_eq!(code_lines(&base, needle).len(), 2, "control: {needle}");
    }
}

/// Spec 1701 (#1483 slice 3d): the closure read's calls, which the scan
/// command made until then.
const SPEC_1701_READ_CALLS: &[&str] =
    &["closure::admission(", "closure::preflight(", "closure::resolve(", "attach_licenses("];

fn read_calls(text: &str) -> Vec<String> {
    SPEC_1701_READ_CALLS.iter().flat_map(|n| code_lines(text, n)).map(str::to_string).collect()
}

/// Spec 1701 (FR-007, FR-012): no code outside `nix/closure/` runs the
/// closure read; and (FR-009) the module reads no environment variable
/// beyond `NIX_STORE_DIR`, which the store-contents join uses.
#[test]
fn the_closure_read_is_not_called_around_the_interface() {
    let closure_dir = crate::common::workspace_root().join("waybill-nix/src/nix/closure");
    let mut found = Vec::new();
    for (path, text) in sources() {
        if path.starts_with(&closure_dir) {
            continue;
        }
        for line in read_calls(production(&text)) {
            found.push(format!("{}: {}", path.display(), line.trim()));
        }
    }
    assert!(found.is_empty(), "the closure read is called around the interface:\n{}", found.join("\n"));
    let mut files = Vec::new();
    rust_files(&closure_dir, &mut files);
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for line in code_lines(production(&text), "env::var") {
            assert!(line.contains("\"NIX_STORE_DIR\""), "{} reads the environment: {line}", f.display());
        }
    }
}

/// Control: the search finds each call the scan command made at the base
/// commit (`f61f95c1`, `cli/scan_cmd.rs`; copied from it).
#[test]
fn the_1701_search_finds_the_calls_there_were() {
    let base = [
        "        match closure::admission(args.nix_closure, offline) {",
        "                    let pre = closure::preflight(&cfg);",
        "                    Ok((sys, pre)) => closure::resolve(&root_path, &sys, &cfg, &pre).map(|mut c| {",
        "                                closure::attach_licenses(&mut c, &rev, &sys, cfg.budget, &pre.ifd);",
    ];
    assert_eq!(read_calls(&base.join("\n")).len(), 4);
    for line in [
        "    // `closure::resolve(` used to be called here",
        "    } = closure_read.unwrap_or_default();",
        "            let added = scan_fs::package_db::nix::closure::emit::components(classified);",
    ] {
        assert!(read_calls(line).is_empty(), "{line}");
    }
    let added = "fn f() { let _ = std::env::var(\"WAYBILL_FIXTURE\"); }";
    assert!(code_lines(added, "env::var").iter().any(|l| !l.contains("\"NIX_STORE_DIR\"")));
}

/// Spec 1701 (US2, FR-008): the evaluation (inside the Haskell pass) and
/// the closure's join keep their order. Since spec 1721 both are passes in
/// the pre-join list, before the point where part 3a's list starts: the
/// list holds them in order, and each named pass runs its step. Control:
/// the base commit's order, the same, and a reordering of either is caught.
#[test]
fn the_nix_passes_and_joins_keep_their_order() {
    const ORDER: &[(&str, &str)] = &[
        ("NIXPKGS_HASKELL", "nhp::enrich("),
        ("CLOSURE_MERGE", "closure::emit::components("),
        ("CLOSURE_IDENTITY", "nhp::closure_identity::reclassify("),
        ("CLOSURE_TWIN_MERGE", "twin_merge::merge("),
        ("CLOSURE_CONTENTS", "run_closure_contents("),
        ("CLOSURE_GRAPH_EDGES", "closure::graph::relationships("),
    ];
    let pre = std::fs::read_to_string(src().join("cli/pre_join_passes.rs")).unwrap();
    let positions_of = |names: &[String], text: &str| -> Vec<usize> {
        names.iter().map(|n| text.find(n.as_str()).unwrap_or_else(|| panic!("{n} not found"))).collect()
    };
    let in_order = |at: &[usize]| at.windows(2).all(|w| w[0] < w[1]);
    let mut steps: Vec<String> = ORDER.iter().map(|(name, _)| format!("Step::Pass(&{name})")).collect();
    steps.push("Step::Point(FixedPoint::ClosureJoin)".to_string());
    let list = pre.split("pub(crate) static PRE_JOIN_PASSES").nth(1).unwrap().split("\n];\n").next().unwrap();
    assert!(in_order(&positions_of(&steps, list)), "the Nix passes and joins changed order in the list");
    for (name, call) in ORDER {
        assert!(runs(&pre, name).contains(call), "{name} does not run {call}");
    }
    // Control: a reordering of the list is caught.
    let swapped = list.replace("Step::Pass(&CLOSURE_IDENTITY)", "Step::Pass(&@)").replace(
        "Step::Pass(&CLOSURE_TWIN_MERGE)",
        "Step::Pass(&CLOSURE_IDENTITY)",
    ).replace("Step::Pass(&@)", "Step::Pass(&CLOSURE_TWIN_MERGE)");
    assert!(!in_order(&positions_of(&steps, &swapped)), "control: a reordering is not caught");
    // Control: the base commit's lines (`7aa8cc3`, `cli/scan_cmd.rs`), in
    // order, before the join moved into the list; the same lines
    // reordered are caught.
    let base = [
        "    scan_fs::catalog::passes::run_passes_async(&order, &mut state, &mut recorded)",
        "            let added = scan_fs::package_db::nix::closure::emit::components(classified);",
        "            let identity = nhp::closure_identity::reclassify(",
        "            let twins = nhp::twin_merge::merge(&mut components, &mut relationships, &classified.raw);",
        "            let contents = run_closure_contents(",
        "            let (edges, unanchored) = scan_fs::package_db::nix::closure::graph::relationships(",
    ];
    // The base ran `nhp::enrich(` inside the list `run_passes_async` ran.
    let base_order: Vec<String> =
        std::iter::once("run_passes_async(").chain(ORDER.iter().skip(1).map(|(_, c)| *c)).map(String::from).collect();
    assert!(in_order(&positions_of(&base_order, &base.join("\n"))));
    let mut swapped = base;
    swapped.swap(2, 3);
    assert!(!in_order(&positions_of(&base_order, &swapped.join("\n"))), "control: a reordering is not caught");
}

/// The text a pre-join pass runs: its `static`, and the function its `run`
/// names, if any.
fn runs(pre: &str, name: &str) -> String {
    let pass = pre.split(&format!("static {name}:")).nth(1).unwrap_or_else(|| panic!("no {name}"));
    let pass = pass.split("\n};\n").next().unwrap();
    let named = pass
        .lines()
        .find_map(|l| {
            let l = l.trim();
            let f = l.strip_prefix("run: Runner::Async(").or_else(|| l.strip_prefix("run: Runner::Blocking("));
            f.map(|f| f.trim_end_matches("),").to_string())
                .or_else(|| l.strip_prefix("run: ").filter(|f| !f.starts_with('|')).map(|f| f.trim_end_matches(',').to_string()))
        })
        .map(|f| function_body(pre, &f).to_string())
        .unwrap_or_default();
    format!("{pass}\n{named}")
}

/// Spec 1720: what each of the 24 passes before the closure join was called
/// by, at the base commit `9620aa56` (`cli/scan_cmd.rs`).
const SPEC_1720_PASS_CALLS: &[&str] = &[
    "root_selector::mark_uncontained(",
    "warn_if_root_heuristic_outranked(",
    "enrich_components(",
    "enrich_dep_graph(",
    "deduplicator::deduplicate(",
    "canonicalize_source_files_by_purl(",
    "reconcile_design_source_tiers(",
    "apply_tier_filter(",
    "build_pkg_alias_map(",
    "SourceSbomContext::load(",
    "attach_bindings_to_components(",
    "auto_detect_repo_identifier(",
    "image_auto_identifier(",
    "resolve_identifiers(",
    "validate_annotator_pair_interleaving(",
    "load_metadata_file(",
    "merge_file_and_flags(",
    "supplement::load(",
    "supplement::merge(",
    "supplement::install(",
    "install_reader_root_anchors(",
    "tag_components_with_layer_digest(",
    "tag_components_with_workspace_member(",
    "apply_scope_filter(",
    "amend_scope_dropped(",
    "apply_operator_asserted_conclusions(",
    "TierConfig::from_flags(",
    "ClosureCompilers::from_closure(",
    "stack_compiler::apply(",
    "stack_projects(",
    "nhp::enrich(",
    "overlay_pins::read(",
    "apply_renames(",
];

fn pre_join_pass_calls(body: &str) -> Vec<String> {
    body.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .filter(|l| SPEC_1720_PASS_CALLS.iter().any(|needle| l.contains(needle)))
        .map(|l| l.trim().to_string())
        .collect()
}

/// Spec 1720 (FR-008, SC-001): `execute` calls none of the 24 passes before
/// the closure join by name. Since spec 1721 that includes the two matches
/// the join made (the deferred root-heuristic warning, and the endpoint
/// renames for backported identities).
#[test]
fn s1720_execute_calls_no_pre_join_pass_by_name() {
    let text = std::fs::read_to_string(src().join("cli/scan_cmd.rs")).unwrap();
    let calls = pre_join_pass_calls(function_body(&text, "execute"));
    assert!(calls.is_empty(), "execute calls a pre-join pass by name:\n{}", calls.join("\n"));
}

/// Control: the search finds each of the 36 calls the group before the
/// closure join made at the base commit (`9620aa56`; the lines below are
/// copied from it, lines 4202-5039).
#[test]
fn s1720_the_pre_join_search_finds_every_call_there_was() {
    let base = [
        "    crate::generate::root_selector::mark_uncontained(&mut components, &cataloger_failures, &root_path, scan_mode);",
        "        warn_if_root_heuristic_outranked(",
        "            enrich_components(&deps_dev_source, &mut components, EnrichmentPass::Initial).await;",
        "        let cd_enriched = cd_enrich_components(&cd_source, &mut components).await;",
        "            crate::enrich::deps_dev_graph::enrich_dep_graph(",
        "    components = crate::resolve::deduplicator::deduplicate(components);",
        "    crate::resolve::deduplicator::canonicalize_source_files_by_purl(&mut components);",
        "            enrich_components(&deps_dev_source, &mut components, EnrichmentPass::PostGraph)",
        "    components = crate::resolve::reconciler::reconcile_design_source_tiers(",
        "    apply_tier_filter(&mut components, &mut relationships, args.tier);",
        "    let pkg_alias_map = build_pkg_alias_map(&args)?;",
        "        let ctx = waybill::binding::SourceSbomContext::load(source_sbom_path).with_context(",
        "            let consumed = attach_bindings_to_components(",
        "            image_auto_identifier(",
        "            waybill::binding::identifiers::auto_detect::auto_detect_repo_identifier(",
        "    let identifiers = waybill::binding::identifiers::resolve_identifiers(",
        "        waybill::binding::user_metadata::validate_annotator_pair_interleaving(&argv)",
        "            waybill::binding::user_metadata::load_metadata_file(p)",
        "    let user_metadata = waybill::binding::user_metadata::merge_file_and_flags(",
        "        let supp = crate::supplement::load(path).with_context(|| {",
        "            crate::supplement::merge(components, relationships, supp).with_context(",
        "        Some(crate::supplement::install(",
        "            (!anchors.is_empty()).then(|| crate::supplement::install_reader_root_anchors(anchors)),",
        "    scan_fs::tag_components_with_layer_digest(",
        "        scan_fs::tag_components_with_workspace_member(&mut components, &canonical_root, scan_mode);",
        "                crate::generate::project_discovery::filter::apply_scope_filter(",
        "        summary.amend_scope_dropped(&dropped_manifest_candidates);",
        "        let promoted = scan_fs::apply_operator_asserted_conclusions(&mut components);",
        "        Some(TierConfig::from_flags(system, args.nix_eval_timeout_secs, ifd_policy))",
        "            let cc = scan_fs::package_db::nix::haskell_packages::closure_compilers::ClosureCompilers::from_closure(",
        "        let projects = stack_projects(&root_path, &exclude_set);",
        "        let applied = stack_compiler::apply(",
        "            scan_fs::package_db::nix::haskell_packages::apply_renames(&renames, &mut relationships);",
        "        nhp::enrich(",
        "                    nhp::overlay_pins::read(&root_path, &files)",
        "        let rewritten = scan_fs::package_db::nix::haskell_packages::apply_renames(",
    ];
    assert_eq!(pre_join_pass_calls(&base.join("\n")).len(), 36, "the search misses a call the base made");
    for needle in SPEC_1720_PASS_CALLS {
        assert!(base.iter().any(|l| l.contains(needle)), "{needle} matches no base line");
    }
}

/// Spec 1721: what each of the closure join's eight steps was called by, at
/// the base commit `7aa8cc3` (`cli/scan_cmd.rs`).
const SPEC_1721_PASS_CALLS: &[&str] = &[
    "closure::emit::components(",
    "merge_closure_components(",
    "load_package_set(",
    "boot_set(",
    "closure_identity::reclassify(",
    "twin_merge::merge(",
    "run_closure_ecosystem_identity(",
    "run_closure_contents(",
    "qualify_backport_identities(",
    "log_backport_census(",
    "closure::graph::relationships(",
    "warn_if_root_heuristic_outranked(",
];

fn join_calls(body: &str) -> Vec<String> {
    body.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .filter(|l| SPEC_1721_PASS_CALLS.iter().any(|needle| l.contains(needle)))
        .map(|l| l.trim().to_string())
        .collect()
}

/// Spec 1721 (FR-007, SC-001): `execute` calls none of the closure join's
/// steps by name; they run as passes in the pre-join list.
#[test]
fn s1721_execute_calls_no_join_step_by_name() {
    let text = std::fs::read_to_string(src().join("cli/scan_cmd.rs")).unwrap();
    let calls = join_calls(function_body(&text, "execute"));
    assert!(calls.is_empty(), "execute calls a join step by name:\n{}", calls.join("\n"));
}

/// Control: the search finds each of the 13 calls the join made in
/// `execute` at the base commit (`7aa8cc3`; the lines below are copied from
/// it, lines 4502-4735).
#[test]
fn s1721_the_join_search_finds_every_call_there_was() {
    let base = [
        "            let added = scan_fs::package_db::nix::closure::emit::components(classified);",
        "                merge_closure_components(&mut components, added);",
        "                    None => match nhp::load_package_set(&root_path, true, &nhp::fetch::HttpSource::new(args.nixpkgs_timeout_secs)) {",
        "                None => match nhp::load_package_set(&root_path, true, &nhp::fetch::HttpSource::new(args.nixpkgs_timeout_secs)) {",
        "                    nhp::PackageSetLoad::Loaded(l) => nhp::boot_set(",
        "            let identity = nhp::closure_identity::reclassify(",
        "            let twins = nhp::twin_merge::merge(&mut components, &mut relationships, &classified.raw);",
        "            closure_ecosystem_identity = Some(run_closure_ecosystem_identity(",
        "            let contents = run_closure_contents(",
        "                scan_fs::package_db::nix::closure::emit::qualify_backport_identities(",
        "            scan_fs::package_db::nix::closure::emit::log_backport_census(&components);",
        "            let (edges, unanchored) = scan_fs::package_db::nix::closure::graph::relationships(",
        "        warn_if_root_heuristic_outranked(",
    ];
    assert_eq!(join_calls(&base.join("\n")).len(), 13, "the search misses a call the base made");
    for needle in SPEC_1721_PASS_CALLS {
        assert!(base.iter().any(|l| l.contains(needle)), "{needle} matches no base line");
    }
}

/// Spec 1704: what each of the central reader function's eight passes was
/// called by, at the base commit `4223f04e` (`package_db/mod.rs`).
const SPEC_1704_PASS_CALLS: &[&str] = &[
    "apply_go_linked_filter(",
    "apply_go_production_set_filter(",
    "apply_go_main_module_filter(",
    "apply_go_mod_why_classification(",
    "apply_go_build_inclusion_unknown_markers(",
    "dedup_installed_db_over_archive_file(",
    "merge_into_existing(",
    "cmake_fetches.search_evidence",
];

/// The body of `fn <name>(` in `text`, up to the next `}` in column 0.
fn function_body<'a>(text: &'a str, name: &str) -> &'a str {
    let start = text.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("no fn {name}"));
    let end = text[start..].find("\n}\n").map_or(text.len(), |e| start + e);
    &text[start..end]
}

fn pass_calls(body: &str) -> Vec<String> {
    body.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .filter(|l| SPEC_1704_PASS_CALLS.iter().any(|needle| l.contains(needle)))
        .map(|l| l.trim().to_string())
        .collect()
}

/// Spec 1704 (SC-001): the central reader function calls none of its
/// passes by name; they run through `run_passes`.
#[test]
fn s1704_read_all_calls_no_pass_by_name() {
    let text = std::fs::read_to_string(scan().join("scan_fs/package_db/mod.rs")).unwrap();
    let calls = pass_calls(function_body(&text, "read_all_with"));
    assert!(calls.is_empty(), "read_all_with calls a pass by name:\n{}", calls.join("\n"));
}

/// Control: the search finds each call `read_all_with` made at the base
/// commit (the lines below are copied from it), and the body extraction
/// stops at the function's end.
#[test]
fn s1704_the_pass_search_finds_every_call_there_was() {
    let base = [
        "    apply_go_linked_filter(&mut out);",
        "    apply_go_production_set_filter(",
        "    apply_go_main_module_filter(&mut out, &main_modules);",
        "    let go_mod_why_outcome = apply_go_mod_why_classification(&mut out);",
        "        apply_go_build_inclusion_unknown_markers(&mut out, &go_mod_why_outcome.classified);",
        "    let mut out = dedup_installed_db_over_archive_file(out);",
        "    cmake::fetches::merge_into_existing(&mut out, &mut cmake_fetches, rootfs);",
        "    for (purl, file) in std::mem::take(&mut cmake_fetches.search_evidence) {",
    ];
    for line in base {
        assert_eq!(pass_calls(line).len(), 1, "not found: {line}");
    }
    assert!(pass_calls("    // apply_go_linked_filter(&mut out) used to be here").is_empty());
    let text = "fn read_all_with(x) {\n    a();\n}\nfn later() {\n    apply_go_linked_filter(&mut out);\n}\n";
    assert!(pass_calls(function_body(text, "read_all_with")).is_empty(), "the body ran past the function");
}

/// Spec 1717 (part 2a): what each of the outer function's 14 component
/// passes was called by, at the base commit `e361764e` (`scan_fs/mod.rs`).
const SPEC_1717_PASS_CALLS: &[&str] = &[
    "apply_go_cache_zip_filter(",
    "attach_inputs_to_projects(",
    "cmake_search_pair::pair(",
    "mark_vendored(",
    "cmake_link_attach::depended_on(",
    "apply_lifecycle_scope_to_edges(",
    "deduplicate(",
    "reconcile_design_source_tiers(",
    "pants_go::enrich(",
    "canonicalize_source_files_by_purl(",
    "synthesize_cpes(",
    "maybe_suppress_scan_target_coord(",
    "tag_main_modules_with_workspace_root(",
    "workspace_root_anchors(",
];

fn component_pass_calls(body: &str) -> Vec<String> {
    body.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .filter(|l| SPEC_1717_PASS_CALLS.iter().any(|needle| l.contains(needle)))
        .map(|l| l.trim().to_string())
        .collect()
}

/// Spec 1717 (SC-001): the outer function calls none of its components
/// stage's passes by name; they run through `run_passes`.
#[test]
fn s1717_scan_path_with_calls_no_component_pass_by_name() {
    let text = std::fs::read_to_string(scan().join("scan_fs/mod.rs")).unwrap();
    let calls = component_pass_calls(function_body(&text, "scan_path_with"));
    assert!(calls.is_empty(), "scan_path_with calls a component pass by name:\n{}", calls.join("\n"));
}

/// Control: the search finds each of the 14 calls `scan_path_with` made at
/// the base commit (the lines below are copied from it, one per pass).
#[test]
fn s1717_the_component_pass_search_finds_every_call_there_was() {
    let base = [
        "    apply_go_cache_zip_filter(&mut components);",
        "    package_db::nix::attach_inputs_to_projects(&components, &mut relationships);",
        "        cmake_search_pair::pair(&mut components, &git_submodule_dirs, cmake_find_coverage.as_mut());",
        "    package_db::cmake::projects::mark_vendored(&mut components, &git_submodule_dirs, root);",
        "        let targeted_before = cmake_link_attach::depended_on(&components, &relationships);",
        "    apply_lifecycle_scope_to_edges(&components, &mut relationships);",
        "    let components = deduplicate(components);",
        "        crate::resolve::reconciler::reconcile_design_source_tiers(components, &mut relationships);",
        "    crate::scan_fs::package_db::pants_go::enrich(",
        "    canonicalize_source_files_by_purl(&mut components);",
        "        c.cpes = synthesize_cpes(c);",
        "        maybe_suppress_scan_target_coord(&components, scan_target_coord);",
        "    tag_main_modules_with_workspace_root(&mut components, root);",
        "        anchors.extend(workspace_root_anchors(&components, &relationships));",
    ];
    assert_eq!(base.len(), SPEC_1717_PASS_CALLS.len());
    for (line, needle) in base.iter().zip(SPEC_1717_PASS_CALLS) {
        assert!(line.contains(needle), "the needle {needle} does not match its base line");
        assert_eq!(component_pass_calls(line).len(), 1, "not found: {line}");
    }
    assert!(component_pass_calls("    // apply_go_cache_zip_filter(&mut components) used to be here").is_empty());
}

/// Spec 1718 (FR-003, SC-001): what the entries stage called by name, one
/// needle per call; 15 calls for the 13 passes (`binary-join` made three).
const SPEC_1718_PASS_CALLS: &[&str] = &[
    "db_entries.extend(binary_tier.entries)",
    "binary::installed_tree(",
    "installed_lib::resolve::resolve(",
    "db_entries.splice(binary_start",
    "library_identity::reconcile(",
    "reconcile_fingerprints(",
    "file_package_owners(",
    "therock::join::join(",
    "join_bundled(",
    "owned::attach(",
    "vendored_owners(",
    "sysdeps_owners",
    "contain_listed(",
    "licence_files::attach::attach(",
    "db_entries.extend(archive_entries)",
];

fn entries_stage_calls(body: &str) -> Vec<String> {
    body.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .filter(|l| SPEC_1718_PASS_CALLS.iter().any(|needle| l.contains(needle)))
        .map(|l| l.trim().to_string())
        .collect()
}

/// Spec 1718 (SC-001): the outer function calls none of its entries
/// stage's passes by name; they run through `run_passes`.
#[test]
fn s1718_scan_path_with_calls_no_entries_stage_pass_by_name() {
    let text = std::fs::read_to_string(scan().join("scan_fs/mod.rs")).unwrap();
    let calls = entries_stage_calls(function_body(&text, "scan_path_with"));
    assert!(calls.is_empty(), "scan_path_with calls an entries-stage pass by name:\n{}", calls.join("\n"));
}

/// Control: the search finds each of the 15 calls `scan_path_with` made at
/// the base commit (`5d6bb9b0`; the lines below are copied from it).
#[test]
fn s1718_the_entries_stage_search_finds_every_call_there_was() {
    let base = [
        "        db_entries.extend(binary_tier.entries);",
        "            None => binary::installed_tree(",
        "            let resolved = package_db::installed_lib::resolve::resolve(",
        "            db_entries.splice(binary_start..binary_start, resolved.entries);",
        "            library_identity::reconcile(&mut db_entries, false);",
        "            library_identity::reconcile_fingerprints(&mut db_entries);",
        "                package_db::installed_lib::resolve::file_package_owners(&db_entries, &resolved.file_attributions);",
        "            let therock = package_db::therock::join::join(&mut db_entries, &embedded_findings, root);",
        "            package_db::installed_lib::resolve::join_bundled(&mut db_entries, root);",
        "                binary::owned::attach(&mut db_entries, &owned_binaries).map(|c| c.wire());",
        "            let vendored = package_db::installed_lib::vendored::vendored_owners(",
        "            for (key, owners) in therock.map(|o| o.sysdeps_owners).unwrap_or_default() {",
        "                package_db::installed_lib::contain::contain_listed(&mut db_entries, &file_owners, root);",
        "            licence_coverage.merge(package_db::licence_files::attach::attach(&mut db_entries, licence_files, root));",
        "        db_entries.extend(archive_entries);",
    ];
    assert_eq!(base.len(), SPEC_1718_PASS_CALLS.len());
    for (line, needle) in base.iter().zip(SPEC_1718_PASS_CALLS) {
        assert!(line.contains(needle), "the needle {needle} does not match its base line");
        assert_eq!(entries_stage_calls(line).len(), 1, "not found: {line}");
    }
    assert!(entries_stage_calls("        // db_entries.extend(archive_entries) used to be here").is_empty());
}

/// Spec 1719 (FR-009, SC-001): what `execute` called by name after the
/// closure join, one needle per call; 28 calls for the 24 passes
/// (`scope-seeds`, `propagation-seeds`, `role-scope` and
/// `nixpkgs-declarations` each wrapped two).
const SPEC_1719_PASS_CALLS: &[&str] = &[
    "closure_root_contents_verdict(",
    "fill_missing_cpes(",
    "apply_cpe_map(",
    "apply_root_cpes(",
    "record_closure_cpe_sources(",
    "root_selector::select_root(",
    "component_root_seeds(",
    "withdraw_compiler_supplied_scope(",
    "scope_propagation::added_seeds(",
    "scope_propagation::anchor_seeds(",
    "propagate_non_runtime_scope_seeded(",
    "apply_lifecycle_scope_to_edges(",
    "runtime::evidence(",
    "assign_role_scope(",
    "withdraw_scope_runtime_evidence_contradicts(",
    "closure_resolved_tier::retier(",
    "boot_library_edges::apply(",
    "bootstrap_boot_scope::apply(",
    "type_artifact_absent_edges(",
    "declarations::run(",
    "declarations::annotate_prose(",
    "run_resolved(",
    "ci_scope::apply(",
    "test_scope::apply(",
    "inherit_nested_scope(",
    "apply_tier_filter(",
    "apply_exclude_scope_filter(",
    "classify_orphans_pre_emit(",
];

fn command_pass_calls(body: &str) -> Vec<String> {
    body.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .filter(|l| SPEC_1719_PASS_CALLS.iter().any(|needle| l.contains(needle)))
        .map(|l| l.trim().to_string())
        .collect()
}

/// Spec 1719 (SC-001): `execute` calls none of the passes after the closure
/// join by name; they run through `run_passes`. Spec 1720 moved the first
/// `--tier` call too (`pass:early-tier-filter`), which until then was the one
/// match left.
#[test]
fn s1719_execute_calls_no_post_join_pass_by_name() {
    let text = std::fs::read_to_string(src().join("cli/scan_cmd.rs")).unwrap();
    let calls = command_pass_calls(function_body(&text, "execute"));
    assert!(calls.is_empty(), "execute calls a post-join pass by name:\n{}", calls.join("\n"));
}

/// Control: the search finds each of the 28 calls `execute` made after the
/// closure join at the base commit (`d94b93ab`; the lines below are copied
/// from it).
#[test]
fn s1719_the_post_join_search_finds_every_call_there_was() {
    let base = [
        "    if let Err(message) = closure_root_contents_verdict(",
        "    fill_missing_cpes(&mut components);",
        "        apply_cpe_map(&mut components, map);",
        "    let synthetic_subject_cpes = apply_root_cpes(",
        "    record_closure_cpe_sources(&mut components);",
        "        let selection = crate::generate::root_selector::select_root(",
        "            crate::generate::graph_completeness::bfs::component_root_seeds(",
        "        crate::resolve::scope_propagation::withdraw_compiler_supplied_scope(",
        "            crate::resolve::scope_propagation::added_seeds(&components, &seeds, &roots)",
        "            crate::resolve::scope_propagation::anchor_seeds(&components, &anchor_seed_candidates, &roots)",
        "            crate::resolve::scope_propagation::propagate_non_runtime_scope_seeded(",
        "        crate::scan_fs::apply_lifecycle_scope_to_edges(&components, &mut relationships);",
        "            Some(Ok(classified)) => scan_fs::package_db::nix::closure::runtime::evidence(",
        "        let role_scope_summary = crate::resolve::closure_role_scope::assign_role_scope(",
        "        crate::resolve::closure_role_scope::withdraw_scope_runtime_evidence_contradicts(",
        "        let retier = crate::resolve::closure_resolved_tier::retier(&mut components);",
        "            crate::resolve::boot_library_edges::apply(&mut components, &mut relationships, closure_compilers.as_ref())",
        "            let marked = crate::resolve::bootstrap_boot_scope::apply(&mut components, closure_compilers.as_ref());",
        "        crate::scan_fs::type_artifact_absent_edges(&components, &mut relationships);",
        "                declarations::run(",
        "                        declarations::annotate_prose(&mut components, &resolutions);",
        "            scan_fs::catalog::dispatch::run_resolved(scan_fs::catalog::builtin::RESOLVED_CATALOGERS, &ctx)?",
        "        scan_fs::ci_scope::apply(&mut components, &roots);",
        "        let coverage = scan_fs::test_scope::apply(&mut components, &relationships, &test_scope_inputs, &roots);",
        "        crate::resolve::scope_propagation::inherit_nested_scope(&mut components);",
        "    apply_tier_filter(&mut components, &mut relationships, args.tier);",
        "    let _ = apply_exclude_scope_filter(&mut components, &mut relationships, &exclude_scope);",
        "        crate::generate::orphan_reason::classify_orphans_pre_emit(",
    ];
    assert_eq!(base.len(), SPEC_1719_PASS_CALLS.len());
    for (line, needle) in base.iter().zip(SPEC_1719_PASS_CALLS) {
        assert!(line.contains(needle), "the needle {needle} does not match its base line");
        assert_eq!(command_pass_calls(line).len(), 1, "not found: {line}");
    }
    assert!(command_pass_calls("    // fill_missing_cpes(&mut components) used to be here").is_empty());
}

/// Spec 1717 (#1889, SC-004): `pants_go` reads its BUILD files from the
/// cataloger and never walks the tree for them.
fn discovery_calls(text: &str) -> Vec<String> {
    production(text)
        .lines()
        .filter(|l| !l.trim_start().starts_with("//") && !l.trim_start().starts_with("///"))
        .filter(|l| l.contains("discover_build_files("))
        .map(|l| l.trim().to_string())
        .collect()
}

#[test]
fn s1717_pants_go_does_not_walk_the_tree_for_build_files() {
    let text = std::fs::read_to_string(crate::common::workspace_root().join("waybill-python/src/pants_go/mod.rs")).unwrap();
    let calls = discovery_calls(&text);
    assert!(calls.is_empty(), "pants_go walks the tree itself:\n{}", calls.join("\n"));
}

/// Control: the search finds the call `enrich` made at the base commit
/// (copied from it).
#[test]
fn s1717_the_discovery_search_finds_the_call_there_was() {
    let base = "        None => pants_common::discover_build_files(scan_root, exclude_set),";
    assert_eq!(discovery_calls(base).len(), 1);
    assert!(discovery_calls("/// falls back to `pants_common::discover_build_files(`").is_empty());
}
