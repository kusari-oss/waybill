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
    go_binary, golang, gradle, haskell, helm, installed_lib, ipk_file, kotlin_dsl, licence_files, maven, nix, npm, nuget, opkg,
    package_archive, pants, deno,
    pants_go, pants_jvm, pants_shell, pip, rpm, rpm_file, scala, swift, therock, vcpkg, yocto,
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
    // Spec 1970: cached `.gem` and `.crate` files, read as their packages
    // and claimed, so binary discovery does not open them.
    &package_archive::gem::GemFileCataloger,
    &package_archive::crate_::CrateFileCataloger,
    // Their entries are produced during the walk; `read_all` took rpm's
    // first.
    &rpm_file::RpmFileCataloger,
    &ipk_file::IpkFileCataloger,
    // Spec 1696: `read_all` read the sqlite rpm database after the walk.
    &rpm::RpmCataloger,
    // Spec 1696: the two readers of claimed paths. Every cataloger that
    // claims is listed above them; one listed below would reject them
    // (`inputs::admit`). Spec 1985 (R8): Maven claims the JARs it
    // identifies, so it comes before go_binary, which reads its claims.
    &maven::MavenCataloger,
    &go_binary::GoBinaryCataloger,
    // Spec 1697: Helm claims nothing and reads no claims.
    &helm::HelmCataloger,
    // Spec 1705: unpinned, after every pinned reader.
    &therock::TheRockCataloger,
    // Spec 2015: Deno claims nothing and reads no claims; unpinned.
    &deno::DenoCataloger,
];

/// What a scan runs: the package readers, then the binary tier (spec
/// 1699). The tier is last because it reads what the readers claimed and
/// two of their facts. `read_all` alone runs [`BUILTIN_CATALOGERS`], which
/// is what `repo report` uses; it has never run the binary tier.
pub(crate) static SCAN_CATALOGERS: std::sync::LazyLock<Vec<&'static dyn Cataloger>> = std::sync::LazyLock::new(|| {
    let mut all: Vec<&'static dyn Cataloger> = BUILTIN_CATALOGERS.to_vec();
    // Spec 1713: licence files. Not a package reader (it emits no entries;
    // `scan_path` attaches what it collects), and it reads the OS packages'
    // claims (FR-010), so it follows every reader.
    all.push(&licence_files::LicenceFilesCataloger);
    // Spec 1961: crypto assets, with --cbom (kept out otherwise).
    all.push(&crate::scan_fs::package_db::go_crypto::GoCryptoCataloger);
    all.push(&crate::scan_fs::binary::BinaryTierCataloger);
    all
});

/// Spec 1700: the resolved phase's catalogers, run by
/// `dispatch::run_resolved` after the scan command's passes and after each
/// opened archive's scan. Not in [`BUILTIN_CATALOGERS`] or
/// [`SCAN_CATALOGERS`]: `admit` would reject them there.
pub(crate) const RESOLVED_CATALOGERS: &[&dyn Cataloger] = &[&crate::scan_fs::file_tier::FileTierCataloger];

/// Spec 1701: tree-phase catalogers that run on every scan, whether or not
/// the package readers do: `scan_path` runs them with
/// `dispatch::run_unwalked` after its readers. The Nix closure read has
/// always run under `--no-package-db`.
pub(crate) const SCAN_WIDE_CATALOGERS: &[&dyn Cataloger] = &[&crate::scan_fs::package_db::nix::closure::ClosureCataloger];

/// Spec 1703: every cataloger a scan can run, from the four lists above, in
/// their order: what `--catalogers` resolves against and `waybill catalogers
/// list` prints. A cataloger added to a list is here without another edit.
pub(crate) static ALL_CATALOGERS: std::sync::LazyLock<Vec<&'static dyn Cataloger>> =
    std::sync::LazyLock::new(|| {
        let mut all: Vec<&'static dyn Cataloger> = SCAN_CATALOGERS.clone();
        all.extend_from_slice(RESOLVED_CATALOGERS);
        all.extend_from_slice(SCAN_WIDE_CATALOGERS);
        all
    });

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
        assert_eq!(declared(ClaimKind::Other), ["gem_file", "crate_file", "ipk_file", "maven"]);
        let readers: Vec<&str> =
            BUILTIN_CATALOGERS.iter().filter(|c| c.reads_claims()).map(|c| c.id().as_str()).collect();
        assert_eq!(readers, ["maven", "go_binary"]);
        // No cataloger that claims is listed after a reader of claims
        // (`inputs::admit`); Maven both claims and reads (spec 1985).
        for (i, reader) in BUILTIN_CATALOGERS.iter().enumerate().filter(|(_, c)| c.reads_claims()) {
            let late = BUILTIN_CATALOGERS[i + 1..].iter().find(|c| c.claims() != ClaimKind::None);
            assert!(late.is_none(), "{} is listed after the reader {}", late.map(|c| c.id().as_str()).unwrap_or(""), reader.id().as_str());
        }
    }

    /// Spec 1699: the binary tier is a cataloger of a scan and not one of
    /// the package readers; it is last, and the scan's list is admitted
    /// whole (its producers and every claimer are before it).
    #[test]
    fn s1699_the_binary_tier_is_last_in_the_scans_list_only() {
        let tier = crate::scan_fs::walk_registry::ReaderId::BINARY_TIER;
        assert!(BUILTIN_CATALOGERS.iter().all(|c| c.id() != tier), "the default list holds the binary tier");
        assert_eq!(SCAN_CATALOGERS.len(), BUILTIN_CATALOGERS.len() + 3, "the licence-file and Go crypto catalogers, and the tier");
        let last = SCAN_CATALOGERS[SCAN_CATALOGERS.len() - 1];
        assert_eq!(last.id(), tier);
        assert!(last.reads_claims());
        assert_eq!(last.claims(), crate::scan_fs::catalog::ClaimKind::None);
        assert!(last.covers().is_empty());
        let (admitted, rejected) = crate::scan_fs::catalog::inputs::admit(&SCAN_CATALOGERS);
        assert_eq!(admitted.len(), SCAN_CATALOGERS.len(), "a cataloger of the scan's list was rejected");
        assert!(rejected.is_empty());
        // Every input it declares is a declared fact some earlier cataloger produces.
        for input in last.inputs() {
            assert!(crate::scan_fs::catalog::facts::DECLARED_FACTS.contains(&input.fact), "{}", input.fact);
            assert!(BUILTIN_CATALOGERS.iter().any(|c| c.id() == input.producer), "{:?}", input.producer.as_str());
        }
    }

    /// Spec 1697: the Helm reader emits three package types, and a chart
    /// that cannot be read withholds the completeness claim for each. No
    /// other reader emits `docker` or `oci`, so no document shows the
    /// difference today; the declaration is pinned here.
    #[test]
    fn s1703_all_catalogers_is_the_four_lists_with_no_repeat() {
        let mut from_lists: Vec<&str> = SCAN_CATALOGERS.iter().map(|c| c.id().as_str()).collect();
        from_lists.extend(RESOLVED_CATALOGERS.iter().map(|c| c.id().as_str()));
        from_lists.extend(SCAN_WIDE_CATALOGERS.iter().map(|c| c.id().as_str()));
        let all: Vec<&str> = ALL_CATALOGERS.iter().map(|c| c.id().as_str()).collect();
        assert_eq!(all, from_lists);
        let mut unique = all.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), all.len(), "a cataloger is in two lists");
        // Spec 1970: `gem_file` and `crate_file`.
        assert_eq!(all.len(), 49);
    }

    #[test]
    fn s1703_every_cataloger_states_measured_tags() {
        use crate::scan_fs::catalog::tags::{Tag, EVIDENCE, TIERS};
        for c in ALL_CATALOGERS.iter() {
            let id = c.id().as_str();
            let tags = c.tags();
            for key in crate::scan_fs::catalog::tags::KEYS {
                assert!(tags.iter().any(|t| t.key() == key), "{id} has no {key} tag");
            }
            for t in tags {
                match t {
                    Tag::Ecosystem(v) => assert!(
                        !v.is_empty() && v.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit()),
                        "{id}: {v:?} is not a PURL type"
                    ),
                    Tag::Tier(v) => assert!(TIERS.contains(v), "{id}: tier {v:?} was not measured"),
                    Tag::Evidence(v) => assert!(EVIDENCE.contains(v), "{id}: evidence {v:?} is not a kind"),
                }
            }
            let mut sorted = tags.to_vec();
            sorted.dedup();
            assert_eq!(sorted.len(), tags.len(), "{id} repeats a tag");
        }
    }

    #[test]
    fn s1703_a_readers_ecosystem_tags_are_what_it_covers() {
        use crate::scan_fs::catalog::tags::Tag;
        for c in BUILTIN_CATALOGERS {
            let ecosystems: Vec<&str> =
                c.tags().iter().filter_map(|t| if let Tag::Ecosystem(v) = t { Some(*v) } else { None }).collect();
            assert_eq!(ecosystems, c.covers(), "{}", c.id().as_str());
        }
    }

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
