//! Running catalogers: registration, finalize, stamping, the error policy.

use std::collections::HashSet;

use waybill_common::resolution::{Relationship, ResolvedComponent};

use super::{CatalogContext, CatalogOutput, Cataloger, CatalogerId, PathClaims};
use crate::scan_fs::package_db::PackageDbEntry;
use crate::scan_fs::walk_registry::{ReaderRegistration, ReaderRegistry};

/// The registration of the cataloger `id`, for a caller that registers it
/// at a pinned position. `None` when `id` is not in `catalogers`.
pub(crate) fn registration_of(
    catalogers: &[&dyn Cataloger],
    id: CatalogerId,
    ctx: &CatalogContext<'_>,
) -> Option<anyhow::Result<ReaderRegistration>> {
    catalogers.iter().find(|c| c.id() == id).map(|c| c.registration(ctx))
}

/// Every cataloger's output, stamped with the cataloger that produced it
/// (FR-012a), in dispatch order.
#[derive(Default)]
pub(crate) struct CatalogOutputs {
    outputs: Vec<(CatalogerId, CatalogOutput)>,
    pinned: HashSet<CatalogerId>,
}

/// What is left once the pinned entries have been taken.
pub(crate) struct Remainder {
    /// Entries of catalogers with no pinned position, in dispatch order.
    pub(crate) entries: Vec<PackageDbEntry>,
    pub(crate) components: Vec<ResolvedComponent>,
    pub(crate) relationships: Vec<Relationship>,
}

impl CatalogOutputs {
    /// The entries of one cataloger, for the place they have always been
    /// appended. Empty when the cataloger failed, was not registered, or
    /// was already taken.
    pub(crate) fn take_entries(&mut self, id: CatalogerId) -> Vec<PackageDbEntry> {
        self.pinned.insert(id);
        self.outputs
            .iter_mut()
            .find(|(i, _)| *i == id)
            .map(|(_, o)| std::mem::take(&mut o.entries))
            .unwrap_or_default()
    }

    /// Every cataloger's path claims, merged.
    pub(crate) fn take_claims(&mut self) -> PathClaims {
        let mut all = PathClaims::default();
        for (_, o) in &mut self.outputs {
            all.extend(std::mem::take(&mut o.claims));
        }
        all
    }

    /// Everything not yet taken: the entries of catalogers no caller
    /// pinned, and every cataloger's components and relationships.
    pub(crate) fn finish(&mut self) -> Remainder {
        let mut rest = Remainder { entries: Vec::new(), components: Vec::new(), relationships: Vec::new() };
        for (id, o) in std::mem::take(&mut self.outputs) {
            debug_assert!(
                !self.pinned.contains(&id) || o.entries.is_empty(),
                "pinned cataloger {} still holds entries",
                id.as_str()
            );
            rest.entries.extend(o.entries);
            rest.components.extend(o.components);
            rest.relationships.extend(o.relationships);
        }
        rest
    }

    /// The identifiers that produced an output, in dispatch order.
    #[cfg(test)]
    pub(crate) fn ids(&self) -> Vec<CatalogerId> {
        self.outputs.iter().map(|(id, _)| *id).collect()
    }
}

/// Calls `finalize` for every cataloger the registry holds, in list order.
///
/// The error policy (FR-010): one warning naming the cataloger, nothing
/// kept from it, and the scan continues.
pub(crate) fn finalize_all(
    catalogers: &[&dyn Cataloger],
    registry: &ReaderRegistry,
    ctx: &CatalogContext<'_>,
) -> CatalogOutputs {
    let mut outputs = Vec::new();
    for cataloger in catalogers {
        let id = cataloger.id();
        let Some(registration) = registry.registrations().iter().find(|r| r.reader_id == id) else {
            continue;
        };
        match cataloger.finalize(ctx, registration) {
            Ok(output) => outputs.push((id, output)),
            Err(error) => {
                tracing::warn!(
                    cataloger = id.as_str(),
                    error = %error,
                    "cataloger failed; its results are not in the document",
                );
            }
        }
    }
    CatalogOutputs { outputs, pinned: HashSet::new() }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::catalog::testing::{Behaviour, Synthetic, FILE_A, FILE_B, ID_A, ID_B};
    use crate::scan_fs::package_db::exclude_path::ExclusionSet;
    use crate::scan_fs::walk_registry::{ReaderRegistryBuilder, ReaderRegistryError, SharedWalker};
    use std::path::Path;

    fn ctx<'a>(root: &'a Path, exclude_set: &'a ExclusionSet) -> CatalogContext<'a> {
        CatalogContext {
            root,
            include_dev: false,
            include_legacy_rpmdb: false,
            scan_mode: crate::scan_fs::ScanMode::Path,
            include_declared_deps: false,
            scan_target_name: None,
            exclude_set,
            no_binary_scan: None,
        }
    }

    /// Registers, walks `root`, finalizes: what `run_shared_walker_pilot`
    /// does for catalogers.
    fn run(root: &Path, catalogers: &[&dyn Cataloger]) -> CatalogOutputs {
        let exclude = ExclusionSet::default();
        let ctx = ctx(root, &exclude);
        let mut builder = ReaderRegistryBuilder::new();
        for c in catalogers {
            builder = builder.register(c.registration(&ctx).unwrap());
        }
        let registry = builder.build().unwrap();
        let mut walker = SharedWalker::new(root, &registry, &exclude);
        walker.run();
        let _ = walker.finish();
        finalize_all(catalogers, &registry, &ctx)
    }

    fn tree(files: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for f in files {
            let p = dir.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "waybill-fixture").unwrap();
        }
        dir
    }

    fn names(entries: &[PackageDbEntry]) -> Vec<&str> {
        entries.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn output_is_stamped_and_entries_keep_the_returned_order() {
        let dir = tree(&[&format!("x/{FILE_A}"), &format!("y/{FILE_A}")]);
        let a = Synthetic::new(ID_A, Behaviour::Entries);
        let mut out = run(dir.path(), &[&a]);
        assert_eq!(out.ids(), vec![ID_A]);
        // The cataloger returns index 1 before index 0; nothing re-sorts.
        assert_eq!(names(&out.take_entries(ID_A)), ["waybill-fixture-a-1", "waybill-fixture-a-0"]);
    }

    #[test]
    fn a_failed_cataloger_has_no_output_and_the_next_one_is_intact() {
        let dir = tree(&[FILE_A, FILE_B]);
        let a = Synthetic::new(ID_A, Behaviour::Fail);
        let b = Synthetic::new(ID_B, Behaviour::Entries);
        let mut out = run(dir.path(), &[&a, &b]);
        assert_eq!(out.ids(), vec![ID_B], "the failed cataloger is not stamped into the outputs");
        assert!(out.take_entries(ID_A).is_empty());
        assert_eq!(names(&out.take_entries(ID_B)), ["waybill-fixture-b-0"]);
    }

    #[test]
    fn nothing_of_a_failed_cataloger_is_kept() {
        let dir = tree(&[FILE_A]);
        let a = Synthetic::new(ID_A, Behaviour::Fail);
        let mut out = run(dir.path(), &[&a]);
        assert!(out.take_claims().paths.is_empty());
        let rest = out.finish();
        assert!(rest.entries.is_empty() && rest.components.is_empty() && rest.relationships.is_empty());
    }

    #[test]
    fn catalogers_finalize_in_list_order() {
        let dir = tree(&[FILE_A, FILE_B]);
        let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut a = Synthetic::new(ID_A, Behaviour::Entries);
        let mut b = Synthetic::new(ID_B, Behaviour::Entries);
        a.order = order.clone();
        b.order = order.clone();
        let out = run(dir.path(), &[&b, &a]);
        assert_eq!(*order.lock().unwrap(), [ID_B.as_str(), ID_A.as_str()]);
        assert_eq!(out.ids(), vec![ID_B, ID_A]);
    }

    #[test]
    fn two_catalogers_with_one_identifier_do_not_build() {
        let exclude = ExclusionSet::default();
        let dir = tree(&[]);
        let ctx = ctx(dir.path(), &exclude);
        let a = Synthetic::new(ID_A, Behaviour::Entries);
        let twin = Synthetic::new(ID_A, Behaviour::Entries);
        let err = ReaderRegistryBuilder::new()
            .register(a.registration(&ctx).unwrap())
            .register(twin.registration(&ctx).unwrap())
            .build()
            .err()
            .unwrap();
        assert!(matches!(err, ReaderRegistryError::DuplicateReaderId(id) if id == ID_A.as_str()));
    }

    #[test]
    fn entries_are_taken_once() {
        let dir = tree(&[FILE_A]);
        let a = Synthetic::new(ID_A, Behaviour::Entries);
        let mut out = run(dir.path(), &[&a]);
        assert_eq!(out.take_entries(ID_A).len(), 1);
        assert!(out.take_entries(ID_A).is_empty());
        assert!(out.finish().entries.is_empty(), "a taken cataloger leaves nothing for the remainder");
    }

    #[test]
    fn an_untaken_cataloger_lands_in_the_remainder_with_every_kind() {
        let dir = tree(&[FILE_A]);
        let a = Synthetic::new(ID_A, Behaviour::EveryKind);
        let mut out = run(dir.path(), &[&a]);
        let claims = out.take_claims();
        assert_eq!(claims.paths.len(), 1);
        assert!(claims.paths.iter().all(|p| p.ends_with(FILE_A)));
        let rest = out.finish();
        assert_eq!(names(&rest.entries), ["waybill-fixture-a-0"]);
        assert_eq!(rest.components.len(), 1);
        assert_eq!(rest.relationships.len(), 1);
    }

    /// FR-008a: a cataloger names only the kinds it produces. Test builds
    /// carry one more kind than release builds (`test_only_kind`), and
    /// every cataloger in the crate compiles against both.
    #[test]
    fn a_cataloger_that_names_only_entries_leaves_every_other_kind_empty() {
        let o = CatalogOutput::from_entries(vec![crate::scan_fs::catalog::testing::entry("waybill-fixture-x")]);
        assert_eq!(o.entries.len(), 1);
        assert!(o.components.is_empty() && o.relationships.is_empty());
        assert_eq!(o.claims, PathClaims::default());
        assert!(o.test_only_kind.is_empty());
    }

    #[test]
    fn a_cataloger_whose_file_is_absent_contributes_nothing() {
        let dir = tree(&["unrelated.txt"]);
        let a = Synthetic::new(ID_A, Behaviour::EveryKind);
        let mut out = run(dir.path(), &[&a]);
        assert!(out.take_claims().paths.is_empty());
        let rest = out.finish();
        assert!(rest.entries.is_empty() && rest.components.is_empty());
    }
}
