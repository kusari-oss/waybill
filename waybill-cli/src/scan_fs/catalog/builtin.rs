//! The built-in catalogers (spec 1689).
//!
//! In the order their `finalize` ran inside the shared-walker pass before
//! they moved here. That order is also the order unpinned results are
//! appended in.
//!
//! **Pinned positions.** Each cataloger below was a reader with a fixed
//! place among the walker registrations and a fixed place where its
//! entries join `read_all`'s output, interleaved with readers that have
//! not moved yet. Both places are kept: `run_shared_walker_pilot` registers
//! it, and `read_all` takes its entries, by identifier at the old place.
//! A cataloger with no pinned place is registered after the pinned ones,
//! and its entries are appended after every pinned reader's.
//!
//! **Adding a reader of this kind:** implement [`Cataloger`] in the
//! reader's module and add one line here. Nothing else.
//!
//! **A reader that knows which files its packages own** (spec 1696)
//! declares `claims()` and returns them with `with_os_claims` (an
//! installed operating-system package's files) or `with_claims`. Its line
//! goes **before `GoBinaryCataloger`**: the two readers of claims see the
//! claims of the catalogers listed before them, and one that claims and
//! is listed after them rejects both (`inputs::admit`; a test below fails
//! first). A reader that takes nothing from the walk registers with
//! `ReaderRegistration::no_walk`.
//!
//! **Moving an existing reader `x` here** (the recipe each entry below
//! followed):
//! 1. In `x`'s module add `pub(crate) struct XCataloger;` and
//!    `impl Cataloger`: `registration` calls the module's `registration()`,
//!    `finalize` calls its `extract_*` and `finalize` with values from the
//!    context and returns `Ok(CatalogOutput::from_entries(..))`.
//! 2. Add `&XCataloger` below, at its place in the old finalize order.
//! 3. In `run_shared_walker_pilot`, register it through `pinned(..)` at
//!    the same position and delete its extract-and-finalize block.
//! 4. In `read_all`, replace the splice of its field with
//!    `catalog.take_entries(ReaderId::X)` on the same line.
//! 5. Delete its field from `SharedPilotOutput`.
//! 6. Make `registration`, `extract_*` and `finalize` private to the module.

use super::Cataloger;
use crate::scan_fs::package_db::{
    alpm, apk, bazel, brew, cargo, cmake, cocoapods, composer, conan, dart, dpkg, elixir, erlang, gem, git_submodule,
    go_binary, golang, gradle, haskell, helm, installed_lib, ipk_file, kotlin_dsl, maven, nix, npm, nuget, opkg, pants,
    pants_go, pants_jvm, pants_shell, pip, rpm, rpm_file, scala, swift, vcpkg, yocto,
};

pub(crate) const BUILTIN_CATALOGERS: &[&dyn Cataloger] = &[
    // Spec 1696: the readers of installed OS-package databases, in the
    // order `read_all` called them before the walk. They take nothing
    // from the walk. Each claims the files its packages own.
    &dpkg::DpkgCataloger,
    &apk::ApkCataloger,
    &alpm::AlpmCataloger,
    &brew::BrewCataloger,
    &opkg::OpkgCataloger,
    // Spec 1697: `read_all` read the Yocto image manifest right after them.
    &yocto::manifest::YoctoManifestCataloger,
    &haskell::HaskellCataloger,
    &erlang::ErlangCataloger,
    &scala::ScalaCataloger,
    &cargo::CargoCataloger,
    &kotlin_dsl::KotlinDslCataloger,
    &gradle::GradleCataloger,
    &gem::GemCataloger,
    &npm::NpmCataloger,
    &nuget::NugetCataloger,
    // Spec 1697: before the other producer of the resolve summary's parts,
    // so its part is first, as it was when `read_all` called this reader.
    &pants::PantsCataloger,
    &pants_jvm::PantsJvmCataloger,
    &pants_shell::PantsShellCataloger,
    &cocoapods::CocoapodsCataloger,
    &composer::ComposerCataloger,
    &dart::DartCataloger,
    &nix::NixCataloger,
    &elixir::ElixirCataloger,
    &swift::SwiftCataloger,
    &vcpkg::VcpkgCataloger,
    &conan::ConanCataloger,
    &bazel::BazelCataloger,
    // Spec 1693: these four finalized after every cataloger above, in this
    // order, when the pilot ran them by hand.
    &pip::PipCataloger,
    &git_submodule::GitSubmoduleCataloger,
    &installed_lib::InstalledLibCataloger,
    // Reads the submodule reader's directories, so it is listed after it.
    &cmake::CmakeCataloger,
    // Spec 1694: `read_all` ran these after the pilot, in this order.
    &yocto::YoctoCataloger,
    &pants_go::PantsGoCataloger,
    &golang::GolangCataloger,
    // Their entries are produced during the walk; `read_all` took rpm's
    // first.
    &rpm_file::RpmFileCataloger,
    &ipk_file::IpkFileCataloger,
    // Spec 1696: `read_all` read the sqlite rpm database after the walk.
    &rpm::RpmCataloger,
    // Spec 1696: the two readers of claimed paths. Every cataloger that
    // claims is listed above them; one listed below would reject them
    // (`inputs::admit`). `read_all` ran go_binary first.
    &go_binary::GoBinaryCataloger,
    // Spec 1697: `read_all` ran Helm between the two. It claims nothing
    // and reads no claims.
    &helm::HelmCataloger,
    &maven::MavenCataloger,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 1693 (FR-005): every built-in's producers are listed before
    /// it, so `admit` rejects none.
    #[test]
    fn no_builtin_is_rejected_for_its_inputs() {
        let (admitted, rejected) = crate::scan_fs::catalog::inputs::admit(BUILTIN_CATALOGERS);
        assert_eq!(admitted.len(), BUILTIN_CATALOGERS.len());
        assert!(rejected.is_empty(), "{:?}", rejected.iter().map(|f| f.cataloger).collect::<Vec<_>>());
    }

    /// Spec 1696: what each built-in declares about path claims. A
    /// cataloger that returns claims of a kind it does not declare loses
    /// its output, and one that declares none is never named as a lost
    /// producer, so the declarations are pinned here by name.
    #[test]
    fn the_claim_declarations_are_the_expected_ones() {
        use crate::scan_fs::catalog::ClaimKind;
        let declared = |kind: ClaimKind| -> Vec<&'static str> {
            BUILTIN_CATALOGERS.iter().filter(|c| c.claims() == kind).map(|c| c.id().as_str()).collect()
        };
        assert_eq!(declared(ClaimKind::Os), ["dpkg", "apk", "alpm", "opkg", "rpm"]);
        assert_eq!(declared(ClaimKind::Other), ["ipk_file"]);
        let readers: Vec<&str> =
            BUILTIN_CATALOGERS.iter().filter(|c| c.reads_claims()).map(|c| c.id().as_str()).collect();
        assert_eq!(readers, ["go_binary", "maven"]);
        // Every cataloger that claims is listed before the first reader.
        let first_reader = BUILTIN_CATALOGERS.iter().position(|c| c.reads_claims());
        let last_claimer = BUILTIN_CATALOGERS.iter().rposition(|c| c.claims() != ClaimKind::None);
        assert!(last_claimer.is_some() && last_claimer < first_reader, "{last_claimer:?} {first_reader:?}");
    }

    /// Spec 1697: the Helm reader emits three package types, and a chart
    /// that cannot be read withholds the completeness claim for each. No
    /// other reader emits `docker` or `oci`, so no document shows the
    /// difference today; the declaration is pinned here.
    #[test]
    fn the_helm_cataloger_covers_charts_and_both_image_types() {
        assert_eq!(helm::HelmCataloger.covers(), ["helm", "docker", "oci"]);
    }

    /// Spec 1692 (FR-008): a failed cataloger's completeness claims are
    /// withheld for what it declares, so each built-in declares something.
    #[test]
    fn every_builtin_declares_what_it_covers() {
        for c in BUILTIN_CATALOGERS {
            let covers = c.covers();
            assert!(!covers.is_empty(), "{} declares no ecosystem", c.id().as_str());
            for e in covers {
                assert!(
                    !e.is_empty() && e.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit()),
                    "{}: {e:?} is not a PURL type",
                    c.id().as_str()
                );
            }
        }
    }
}
