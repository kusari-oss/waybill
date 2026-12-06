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
fn the_migrated_list_is_the_expected_forty() {
    // 39 module names: `yocto` holds two catalogers (the recipe reader and,
    // since spec 1697, the image-manifest reader).
    assert_eq!(
        migrated(),
        [
            "alpm", "apk", "bazel", "brew", "cargo", "cmake", "cocoapods", "composer", "conan", "dart", "dpkg",
            "elixir", "erlang", "gem", "git_submodule", "go_binary", "golang", "gradle", "haskell", "helm",
            "installed_lib", "ipk_file", "kotlin_dsl", "maven", "nix", "npm", "nuget", "opkg", "pants", "pants_go",
            "pants_jvm", "pants_shell", "pip", "rpm", "rpm_file", "scala", "swift", "vcpkg", "yocto", "yocto",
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
        let fake = vec![(src().join("scan_fs/package_db/mod.rs"), line.to_string())];
        assert_eq!(calls_by_path(&fake).len(), 1, "not found, or found twice: {line}");
    }
    // A comment naming a path, and the two passes that stay, are not calls.
    for line in [
        "    // `golang::read(` used to be called here",
        "    crate::scan_fs::package_db::pants_go::enrich(",
        "    out.extend(yocto::manifest::read(rootfs));",
    ] {
        let fake = vec![(src().join("scan_fs/package_db/mod.rs"), line.to_string())];
        assert!(calls_by_path(&fake).is_empty(), "{line}");
    }
    // A reader's own module may name its own functions.
    let own = vec![(src().join("scan_fs/package_db/golang/legacy.rs"), "golang::legacy::registration()".to_string())];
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
        let fake = vec![(src().join("scan_fs/package_db/mod.rs"), line.to_string())];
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
        let fake = vec![(src().join("scan_fs/package_db/mod.rs"), line.to_string())];
        assert!(calls_by(&fake, SPEC_1696_CALL_PATHS).is_empty(), "{line}");
    }
    // A reader's own module may name its own functions.
    let own = vec![(src().join("scan_fs/package_db/dpkg.rs"), "        let entries = match read(ctx.root, dpkg::read(".to_string())];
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
    assert!(!src().join("scan_fs/package_db/rpmdb_bdb.rs").exists());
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
        let fake = vec![(src().join("scan_fs/package_db/mod.rs"), line.to_string())];
        assert_eq!(calls_by(&fake, SPEC_1697_CALL_PATHS).len(), 1, "not found, or found twice: {line}");
    }
    for line in [
        "    // `helm::read(` used to be called here",
        "    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::HELM));",
        "    diagnostics.helm_extraction_mode = shared_pilot.catalog.resolve(&helm::EXTRACTION_MODE);",
        "        shared_pilot.catalog.take_fact(&pants::RESOLVE_PART).into_iter().map(|(_, part)| part),",
        "    out.extend(yocto::recipe_entries(rootfs));",
    ] {
        let fake = vec![(src().join("scan_fs/package_db/mod.rs"), line.to_string())];
        assert!(calls_by(&fake, SPEC_1697_CALL_PATHS).is_empty(), "{line}");
    }
    let own = vec![(src().join("scan_fs/package_db/helm.rs"), "match helm::read(ctx.root, ctx.helm) {".to_string())];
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
        .map(|(p, _)| p.strip_prefix(src()).unwrap().display().to_string())
        .collect();
    namers.sort();
    assert_eq!(namers, ["cli/scan_cmd.rs", "scan_fs/catalog/context.rs"], "{namers:?}");
    // Control: the builder names both variables.
    let context = std::fs::read_to_string(src().join("scan_fs/catalog/context.rs")).unwrap();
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
    let golang = src().join("scan_fs/package_db/golang");
    let offenders: Vec<String> = sources()
        .into_iter()
        .filter(|(p, text)| p.starts_with(&golang) && !reads(text).is_empty())
        .map(|(p, _)| p.display().to_string())
        .collect();
    assert!(offenders.is_empty(), "the Go reader reads a flag-set variable: {offenders:?}");
    // Control: the search finds all three where the context is built.
    let context = std::fs::read_to_string(src().join("scan_fs/catalog/context.rs")).unwrap();
    assert_eq!(reads(&context), moved, "the control found less than the three in catalog/context.rs");
}

/// Spec 1693, 1694 and 1696 (SC-003): what the pilot carries is the
/// catalog and nothing by hand (18 fields before spec 1693, 10 before
/// spec 1694, 3 before spec 1696).
#[test]
fn the_pilot_output_has_one_field() {
    let text = std::fs::read_to_string(src().join("scan_fs/package_db/mod.rs")).unwrap();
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
    // (npm was the recoverable example until spec 1698, when a version 1
    // lockfile stopped being an error of the whole reader.)
    assert!(text("scan_fs/package_db/helm.rs").contains("CatalogError::recoverable("));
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
    let outer = std::fs::read_to_string(src().join("scan_fs/mod.rs")).unwrap();
    assert!(!outer.contains("\"WAYBILL_INCLUDE_TEST_BINARIES\""), "scan_path reads the binary tier's setting itself");
    // It is read in the one place the context is built.
    let context = std::fs::read_to_string(src().join("scan_fs/catalog/context.rs")).unwrap();
    assert!(context.contains("\"WAYBILL_INCLUDE_TEST_BINARIES\""));
}

/// Control: the search finds the call there was at the base commit
/// (`1593b881`, `scan_fs/mod.rs`; copied from it), and the variable read.
#[test]
fn the_1699_path_search_finds_the_call_there_was() {
    let line = "        let (binary_entries, owned_binaries, archive_findings) = binary::read(";
    let fake = vec![(src().join("scan_fs/mod.rs"), line.to_string())];
    assert_eq!(calls_by(&fake, SPEC_1699_CALL_PATHS).len(), 1, "not found, or found twice");
    for line in [
        "        // `binary::read(` used to be called here",
        "        let binary_tier = scan_result.binary_tier;",
        "            None => binary::installed_tree(",
    ] {
        let fake = vec![(src().join("scan_fs/mod.rs"), line.to_string())];
        assert!(calls_by(&fake, SPEC_1699_CALL_PATHS).is_empty(), "{line}");
    }
    let base = "        let include_test_binaries = std::env::var(\"WAYBILL_INCLUDE_TEST_BINARIES\")";
    assert!(base.contains("\"WAYBILL_INCLUDE_TEST_BINARIES\""));
}
