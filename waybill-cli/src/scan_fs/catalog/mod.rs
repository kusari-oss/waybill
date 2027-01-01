//! The scanner's side of the catalogers (spec 2025). The interface every
//! cataloger implements (`Cataloger`, `CatalogContext`, `CatalogOutput`, and
//! the document, failure, input and selection types) lives in
//! `waybill_catalog::catalog` and is re-exported here, so its paths are
//! unchanged. What stays is what knows the scanner: the built-in list, the
//! dispatcher, imports, passes, plugins, the declared facts, and the two
//! constructors below.

use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

pub use waybill_catalog::catalog::*;

use crate::scan_fs::package_db::exclude_path::ExclusionSet;
use selection::FlagState;

pub(crate) mod builtin;
pub(crate) mod context;
pub(crate) mod dispatch;
pub(crate) mod facts;
pub(crate) mod import;
pub(crate) mod passes;
pub(crate) mod plugin;
pub(crate) mod selection;
#[cfg(test)]
mod tag_consistency;

/// The synthetic cataloger (`waybill_catalog::catalog::testing`), with this
/// crate's declared facts beside its own.
#[cfg(test)]
pub(crate) mod testing {
    pub(crate) use waybill_catalog::catalog::testing::*;

    /// The production declarations plus the synthetic ones (not the
    /// undeclared one).
    pub(crate) fn test_facts() -> Vec<&'static str> {
        let mut all = super::facts::DECLARED_FACTS.to_vec();
        all.extend(waybill_catalog::catalog::testing::synthetic_facts());
        all
    }
}

/// The context of a resolved-phase run (spec 1700). Only the four
/// values a resolved-phase cataloger reads are taken; every
/// tree-phase field holds its default, which no resolved-phase
/// cataloger reads.
pub(crate) fn for_resolved_phase<'a>(
    root: &'a Path,
    exclude_set: &'a ExclusionSet,
    file_tier: &'a crate::scan_fs::file_tier::FileTierOptions,
    resolved: &'a ResolvedSet<'a>,
) -> CatalogContext<'a> {
    CatalogContext {
        root,
        include_dev: false,
        scan_mode: crate::scan_fs::ScanMode::Path,
        include_declared_deps: false,
        scan_target_name: None,
        exclude_set,
        flags: selection::FlagState::DEFAULT,
        gradle: &crate::scan_fs::package_db::gradle::OPTIONS_OFF,
        offline: false,
        include_vendored: false,
        inputs: &inputs::Inputs::NONE,
        rpm: &crate::scan_fs::package_db::rpm_file::CONFIG_DEFAULT,
        go: &crate::scan_fs::package_db::golang::GO_OPTIONS_OFF,
        helm: &crate::scan_fs::package_db::helm::HELM_OPTIONS_OFF,
        cargo: &crate::scan_fs::package_db::cargo::configured::CARGO_OPTIONS_OFF,
        distro_version: None,
        os_id: None,
        claims: PathClaims::none(),
        os_claims: PathClaims::none(),
        imported_claims: PathClaims::none(),
        include_test_binaries: false,
        file_tier,
        resolved,
        nix_closure: crate::scan_fs::package_db::nix::closure::closure_options_off(),
        deselected: &NONE_DESELECTED,
        dump: None,
        identity: crate::scan_fs::binary::identity::embedded(),
    }
}


/// The state of a scan given these flags (spec 2025: a function beside the
/// command line, since `FlagState` lives in `waybill_catalog`). The one place a
/// `--no-binary-scan` mode becomes the catalogers it removes (spec 1718,
/// spec 1956).
pub(crate) fn flag_state(
    no_binary_scan: Option<waybill_catalog::catalog::flags::BinaryScanMode>,
    package_db_off: bool,
    file_tier_off: bool,
    closure_requested: bool,
) -> FlagState {
    use waybill_catalog::catalog::flags::BinaryScanMode;
    FlagState {
        go_binary_off: matches!(no_binary_scan, Some(BinaryScanMode::Go | BinaryScanMode::All)),
        binary_tier_off: matches!(no_binary_scan, Some(BinaryScanMode::All)),
        package_db_off,
        file_tier_off,
        closure_requested,
        cbom_requested: false,
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1700_tests {
    use super::*;

    /// Spec 1700: the resolved phase's context carries exactly what it was
    /// given, and every tree-phase field holds its default. The
    /// destructure has no `..`, so a field added later must be named here.
    #[test]
    fn s1700_the_resolved_phase_context_holds_only_what_it_was_given() {
        let exclude = ExclusionSet::default();
        let options = crate::scan_fs::file_tier::FileTierOptions::OFF;
        let held = [crate::scan_fs::catalog::testing::component("one")];
        let accounted = [PathBuf::from("t/x")];
        let resolved = ResolvedSet { components: &held, accounted: &accounted };
        let ctx = for_resolved_phase(Path::new("/waybill-fixture-root"), &exclude, &options, &resolved);
        let CatalogContext {
            root,
            include_dev,
            scan_mode,
            include_declared_deps,
            scan_target_name,
            exclude_set,
            flags,
            gradle,
            offline,
            include_vendored,
            inputs,
            rpm,
            go,
            helm,
            distro_version,
            os_id,
            claims,
            os_claims,
            imported_claims,
            include_test_binaries,
            file_tier,
            resolved: got,
            nix_closure,
            deselected,
            dump,
            identity: _,
            cargo: _,
        } = ctx;
        assert!(deselected.is_empty() && dump.is_none());
        assert_eq!(root, Path::new("/waybill-fixture-root"));
        assert!(std::ptr::eq(exclude_set, &exclude) && std::ptr::eq(file_tier, &options));
        assert_eq!((got.components.len(), got.accounted.len()), (1, 1));
        assert!(!include_dev && !include_declared_deps && !offline && !include_vendored && !include_test_binaries);
        assert_eq!(scan_mode, crate::scan_fs::ScanMode::Path);
        assert!(scan_target_name.is_none() && flags == selection::FlagState::DEFAULT && distro_version.is_none() && os_id.is_none());
        assert!(inputs.items.is_empty() && claims.is_empty() && os_claims.is_empty() && imported_claims.is_empty());
        assert!(std::ptr::eq(gradle, &crate::scan_fs::package_db::gradle::OPTIONS_OFF));
        assert!(std::ptr::eq(rpm, &crate::scan_fs::package_db::rpm_file::CONFIG_DEFAULT));
        assert!(std::ptr::eq(go, &crate::scan_fs::package_db::golang::GO_OPTIONS_OFF));
        assert!(std::ptr::eq(helm, &crate::scan_fs::package_db::helm::HELM_OPTIONS_OFF));
        assert!(std::ptr::eq(nix_closure, crate::scan_fs::package_db::nix::closure::closure_options_off()));
        assert!(!nix_closure.requested, "the resolved phase never reads a closure");
    }
}
