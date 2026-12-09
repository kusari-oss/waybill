//! CMake exported-targets files (spec 1532, #1563; research R3).
//!
//! `install(EXPORT)` writes a main file (`<Pkg>Targets.cmake`,
//! `<pkg>-targets.cmake`, `<Pkg>Exports.cmake`) that sets `_IMPORT_PREFIX` to
//! the file's directory raised N times, and one file per configuration
//! (`…-<config>.cmake`) whose `set_target_properties` name each target's
//! installed file in `IMPORTED_LOCATION[_<CONFIG>]`. Both are read
//! textually; nothing is evaluated.
//!
//! Spec 1710 (#1807): a hand-written package config (`<Pkg>Config.cmake`,
//! `<pkg>-config.cmake`) that derives its own prefix variable the same way,
//! from `${CMAKE_CURRENT_LIST_FILE}`, and names files under it, is read the
//! same way ([`Role::PackageConfig`]).

use super::cmake_version::{commands, strip_comments};

/// Which file of an export set this is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Role {
    Main,
    Config(String),
    /// Spec 1710: a package config file; read only when it derives its own
    /// prefix ([`Parsed::var`]).
    PackageConfig,
}

/// The role a file name selects, or `None` when it is not an
/// exported-targets file.
pub(crate) fn classify(file_name: &str) -> Option<Role> {
    classify_with_base(file_name).map(|(role, _)| role)
}

/// The role and the package name the file is named for (`elfioTargets.cmake`
/// → `elfio`). The package name feeds the CMake search-location rules, which
/// accept `<prefix>/(lib*|share)/<name>*/cmake/`.
pub(crate) fn classify_with_base(file_name: &str) -> Option<(Role, &str)> {
    let stem = file_name.strip_suffix(".cmake")?;
    for marker in ["Targets", "Exports", "-targets"] {
        if let Some(base) = stem.strip_suffix(marker) {
            return (!base.is_empty() && !base.ends_with('-')).then_some((Role::Main, base));
        }
    }
    for marker in ["Targets-", "Exports-", "-targets-"] {
        if let Some(i) = stem.rfind(marker) {
            let (base, cfg) = (&stem[..i], &stem[i + marker.len()..]);
            if !base.is_empty() && !cfg.is_empty() && cfg.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Some((Role::Config(cfg.to_ascii_lowercase()), base));
            }
        }
    }
    None
}

/// Spec 1710: the package a config file's name declares
/// (`AMDDeviceLibsConfig.cmake` → `AMDDeviceLibs`, `openmp-config.cmake` →
/// `openmp`), or `None` when it is not a package config file.
pub(crate) fn classify_config(file_name: &str) -> Option<&str> {
    let stem = file_name.strip_suffix(".cmake")?;
    let base = stem.strip_suffix("-config").or_else(|| stem.strip_suffix("Config"))?;
    (!base.is_empty() && !base.ends_with('-')).then_some(base)
}

/// What one exported-targets file says.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Parsed {
    /// `Some(n)` when the file computes [`Parsed::var`] from its own
    /// location (`get_filename_component(<var> "${CMAKE_CURRENT_LIST_FILE}" PATH)`)
    /// and raises it `n` times. `None` otherwise.
    pub(crate) raise: Option<usize>,
    /// Spec 1710: the variable so derived: `_IMPORT_PREFIX` when the file
    /// derives it, otherwise the first variable derived that way.
    pub(crate) var: Option<String>,
    /// Raw `IMPORTED_LOCATION` / `IMPORTED_LOCATION_<CONFIG>` values, in
    /// file order.
    pub(crate) locations: Vec<String>,
    /// Spec 1711 (FR-012): `<f>` of each top-level
    /// `include(${CMAKE_CURRENT_LIST_DIR}/<f>)` naming a version file in the
    /// file's own directory (see [`version_include`]), in file order.
    pub(crate) version_includes: Vec<String>,
}

/// Spec 1711 (research R5): the file an `include()` argument names when it
/// is exactly `${CMAKE_CURRENT_LIST_DIR}/<f>`, `<f>` a plain file name (no
/// `/`, `$` or `..`) ending `-version.cmake` or `Version.cmake` (exact case,
/// the endings of CMake's own version files). A targets file a config
/// includes the same way is never a version file.
fn version_include(arg: &str) -> Option<&str> {
    let f = arg.strip_prefix("${CMAKE_CURRENT_LIST_DIR}/")?;
    if f.contains('/') || f.contains('$') || f.contains("..") {
        return None;
    }
    let stem = f.strip_suffix("-version.cmake").or_else(|| f.strip_suffix("Version.cmake"))?;
    (!stem.is_empty()).then_some(f)
}

pub(crate) fn parse(content: &str) -> Parsed {
    let text = strip_comments(content);
    let mut out = Parsed::default();
    // Each variable derived from the file's own location, in order of first
    // derivation, with its raise count. Deriving it again restarts the count.
    let mut derived: Vec<(String, usize)> = Vec::new();
    // Block depth, as `cmake_version::parse` counts it: an include inside a
    // block may not run, so only a top-level one names a version file.
    let mut depth: usize = 0;
    for (command, args) in commands(&text) {
        let command = command.to_ascii_lowercase();
        let a: Vec<&str> = args.iter().map(|x| x.text.as_str()).collect();
        match command.as_str() {
            "if" | "foreach" | "while" | "function" | "macro" | "block" => depth += 1,
            "endif" | "endforeach" | "endwhile" | "endfunction" | "endmacro" | "endblock" => {
                depth = depth.saturating_sub(1)
            }
            "include" if depth == 0 && a.len() == 1 => {
                if let Some(f) = version_include(a[0]) {
                    out.version_includes.push(f.to_string());
                }
            }
            "get_filename_component" if a.get(2) == Some(&"PATH") => {
                let (Some(var), Some(from)) = (a.first().copied(), a.get(1).copied()) else { continue };
                if from == "${CMAKE_CURRENT_LIST_FILE}" {
                    match derived.iter_mut().find(|(v, _)| v == var) {
                        Some(d) => d.1 = 0,
                        None => derived.push((var.to_string(), 0)),
                    }
                } else if from == format!("${{{var}}}") {
                    if let Some(d) = derived.iter_mut().find(|(v, _)| v == var) {
                        d.1 += 1;
                    }
                }
            }
            "set_target_properties" => {
                let mut it = a.iter().skip_while(|x| **x != "PROPERTIES").skip(1);
                while let Some(key) = it.next() {
                    let Some(value) = it.next() else { break };
                    if *key == "IMPORTED_LOCATION" || key.starts_with("IMPORTED_LOCATION_") {
                        out.locations.push((*value).to_string());
                    }
                }
            }
            _ => {}
        }
    }
    let chosen = derived.iter().find(|(v, _)| v == IMPORT_PREFIX).or_else(|| derived.first());
    if let Some((var, raise)) = chosen {
        out.var = Some(var.clone());
        out.raise = Some(*raise);
    }
    out
}

/// The variable CMake's generated exported-targets files derive.
pub(crate) const IMPORT_PREFIX: &str = "_IMPORT_PREFIX";

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    const MAIN: &str = include_str!("testdata/WaybillFixturePTargets.cmake.txt");
    const RELEASE: &str = include_str!("testdata/WaybillFixturePTargets-release.cmake.txt");

    #[test]
    fn classify_roles() {
        assert_eq!(classify("WaybillFixturePTargets.cmake"), Some(Role::Main));
        assert_eq!(classify("waybill-fixture-q-targets.cmake"), Some(Role::Main));
        assert_eq!(classify("LLVMExports.cmake"), Some(Role::Main));
        assert_eq!(classify("WaybillFixturePTargets-release.cmake"), Some(Role::Config("release".into())));
        assert_eq!(classify("waybill-fixture-q-targets-release.cmake"), Some(Role::Config("release".into())));
        assert_eq!(classify("LLVMExports-RelWithDebInfo.cmake"), Some(Role::Config("relwithdebinfo".into())));
        assert_eq!(classify_with_base("elfioTargets.cmake").map(|x| x.1), Some("elfio"));
        assert_eq!(classify_with_base("waybill-fixture-q-targets-release.cmake").map(|x| x.1), Some("waybill-fixture-q"));
        for n in ["FooTargets.cmake.in", "targets.cmake", "-targets.cmake", "FooConfig.cmake",
                  "FooConfigVersion.cmake", "Targets.cmake", "FooTargets-.cmake", "foo-targets-a.b.cmake"] {
            assert_eq!(classify(n), None, "{n}");
        }
    }

    /// Spec 1711 (research R5): which `include()` names a version file.
    #[test]
    fn s1711_version_includes() {
        let p = parse(
            "include(${CMAKE_CURRENT_LIST_DIR}/foo-version.cmake)\n\
             include(\"${CMAKE_CURRENT_LIST_DIR}/FooConfigVersion.cmake\")\n\
             include(${foo_DIR}/foo-version.cmake)\n\
             include(${CMAKE_CURRENT_LIST_DIR}/sub/foo-version.cmake)\n\
             include(${CMAKE_CURRENT_LIST_DIR}/../foo-version.cmake)\n\
             include(${CMAKE_CURRENT_LIST_DIR}/fooTargets.cmake)\n\
             include(${CMAKE_CURRENT_LIST_DIR}/foo-VERSION.cmake)\n\
             include(${CMAKE_CURRENT_LIST_DIR}/-version.cmake)\n\
             include(${CMAKE_CURRENT_LIST_DIR}/bar-version.cmake OPTIONAL)\n\
             if(TRUE)\n  include(${CMAKE_CURRENT_LIST_DIR}/baz-version.cmake)\nendif()\n\
             include(${CMAKE_CURRENT_LIST_DIR}/qux-version.cmake)\n",
        );
        assert_eq!(p.version_includes, ["foo-version.cmake", "FooConfigVersion.cmake", "qux-version.cmake"]);
    }

    /// Spec 1710: config file names.
    #[test]
    fn s1710_classify_config() {
        assert_eq!(classify_config("AMDDeviceLibsConfig.cmake"), Some("AMDDeviceLibs"));
        assert_eq!(classify_config("openmp-config.cmake"), Some("openmp"));
        for n in ["Config.cmake", "-config.cmake", "FooConfigVersion.cmake", "foo-config-version.cmake",
                  "FooTargets.cmake", "FindFoo.cmake", "FooConfig.cmake.in", "foo--config.cmake"] {
            assert_eq!(classify_config(n), None, "{n}");
        }
    }

    /// Spec 1710: a hand-written config deriving its own variable.
    #[test]
    fn s1710_a_custom_prefix_variable() {
        let p = parse(
            "get_filename_component(WF_P \"${CMAKE_CURRENT_LIST_FILE}\" PATH)\n\
             get_filename_component(WF_P \"${WF_P}\" PATH)\n\
             get_filename_component(WF_P \"${WF_P}\" PATH)\n\
             add_library(a STATIC IMPORTED)\n\
             set_target_properties(a PROPERTIES IMPORTED_LOCATION \"${WF_P}/x/a.bc\")\n",
        );
        assert_eq!((p.var.as_deref(), p.raise), (Some("WF_P"), Some(2)));
        assert_eq!(p.locations, ["${WF_P}/x/a.bc"]);
    }

    /// `_IMPORT_PREFIX` wins over another derived variable, so generated
    /// files read as before; a raise of another variable is not counted.
    #[test]
    fn s1710_import_prefix_is_preferred() {
        let p = parse(
            "get_filename_component(OTHER \"${CMAKE_CURRENT_LIST_FILE}\" PATH)\n\
             get_filename_component(_IMPORT_PREFIX \"${CMAKE_CURRENT_LIST_FILE}\" PATH)\n\
             get_filename_component(_IMPORT_PREFIX \"${_IMPORT_PREFIX}\" PATH)\n\
             get_filename_component(OTHER \"${_IMPORT_PREFIX}\" PATH)\n",
        );
        assert_eq!((p.var.as_deref(), p.raise), (Some("_IMPORT_PREFIX"), Some(1)));
    }

    /// `configure_package_config_file`'s form derives nothing.
    #[test]
    fn s1710_a_generated_package_config_derives_nothing() {
        let p = parse("get_filename_component(PACKAGE_PREFIX_DIR \"${CMAKE_CURRENT_LIST_DIR}/../../../\" ABSOLUTE)\n");
        assert_eq!((p.var, p.raise), (None, None));
    }

    /// A main file CMake 4.4.5 generated: three raises.
    #[test]
    fn a_generated_main_file() {
        let p = parse(MAIN);
        assert_eq!(p.raise, Some(3));
        assert!(p.locations.is_empty());
    }

    /// The matching release file: static archive, shared library, executable.
    #[test]
    fn a_generated_release_file() {
        let p = parse(RELEASE);
        assert_eq!(p.raise, None);
        assert_eq!(p.locations.len(), 3, "{:?}", p.locations);
        assert!(p.locations.iter().all(|l| l.starts_with("${_IMPORT_PREFIX}/")));
        assert!(p.locations[0].ends_with("/lib/libops.a"));
        assert!(p.locations[2].ends_with("/bin/tool"));
    }

    #[test]
    fn every_configuration_location_is_read() {
        let p = parse(
            "set_target_properties(x::y PROPERTIES\n  IMPORTED_LOCATION \"${_IMPORT_PREFIX}/lib/a.so\"\n  IMPORTED_LOCATION_DEBUG \"${_IMPORT_PREFIX}/lib/a_d.so\"\n  IMPORTED_SONAME_DEBUG \"liba_d.so\"\n  IMPORTED_IMPLIB_RELEASE \"${_IMPORT_PREFIX}/lib/a.lib\"\n  INTERFACE_INCLUDE_DIRECTORIES \"${_IMPORT_PREFIX}/include\"\n  )\n",
        );
        assert_eq!(p.locations, vec!["${_IMPORT_PREFIX}/lib/a.so", "${_IMPORT_PREFIX}/lib/a_d.so"]);
    }

    #[test]
    fn comments_and_truncation() {
        let p = parse("# set_target_properties(x PROPERTIES IMPORTED_LOCATION \"/x\")\nset_target_properties(y PROPERTIES IMPORTED_LOCATION \"${_IMPORT_PREFIX}/y\")\nset_target_properties(z PROPERTIES IMPORTED_LOC");
        assert_eq!(p.locations, vec!["${_IMPORT_PREFIX}/y"]);
    }

    #[test]
    fn raises_need_a_base() {
        // Raises without the base line do not define a prefix.
        let p = parse("get_filename_component(_IMPORT_PREFIX \"${_IMPORT_PREFIX}\" PATH)\n");
        assert_eq!(p.raise, None);
        let p = parse("get_filename_component(_IMPORT_PREFIX \"${CMAKE_CURRENT_LIST_FILE}\" PATH)\n");
        assert_eq!(p.raise, Some(0));
    }
}
